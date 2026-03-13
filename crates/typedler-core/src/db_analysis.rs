use std::collections::HashMap;
use std::env;
use std::future::Future;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;
use tokio_postgres::types::{Kind, Type};
use tokio_postgres::{Client, NoTls, Statement};

use crate::{
    AnalysisStatus, ColumnProvenance, DbAnalysisResult, DbMode, Diagnostic, DiagnosticCategory,
    LoweredQuery, LoweringStatus, ParameterMetadata, ParseResult, ParseStatus, ParserBaseline,
    QueryCardinality, ResultColumnMetadata, RuntimeProfile, SourceSpan,
};

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 55432;
const DEFAULT_USER: &str = "sql_lint";
const DEFAULT_PASSWORD: &str = "sql_lint";
const DEFAULT_DATABASE: &str = "sql_lint";
const DEFAULT_TIMEOUT_MS: u64 = 1_500;
const DEFAULT_SEARCH_PATH: &[&str] = &["pg_catalog", "public"];

const DB_VERSION_QUERY: &str = "select current_setting('server_version_num')";
const SCHEMA_FINGERPRINT_QUERY: &str = r#"
select
  n.nspname::text,
  c.relname::text,
  c.relkind::text,
  coalesce(a.attnum::text, ''),
  coalesce(a.attname, ''),
  coalesce(pg_catalog.format_type(a.atttypid, a.atttypmod), ''),
  coalesce(a.attnotnull::text, '')
from pg_catalog.pg_namespace as n
join pg_catalog.pg_class as c
  on c.relnamespace = n.oid
left join pg_catalog.pg_attribute as a
  on a.attrelid = c.oid
 and a.attnum > 0
 and not a.attisdropped
where n.nspname = any (current_schemas(false))
  and n.nspname <> 'pg_catalog'
  and c.relkind in ('r', 'p', 'v', 'm', 'f')
order by
  n.nspname,
  c.relname,
  c.relkind,
  a.attnum
"#;
const PROVENANCE_QUERY: &str = r#"
select
  n.nspname::text,
  c.relname::text,
  a.attname::text,
  a.attnotnull
from pg_catalog.pg_attribute as a
join pg_catalog.pg_class as c
  on c.oid = a.attrelid
join pg_catalog.pg_namespace as n
  on n.oid = c.relnamespace
where a.attrelid = $1
  and a.attnum = $2
  and not a.attisdropped
"#;

pub(crate) struct DbAnalysisOutcome {
    pub result: DbAnalysisResult,
    pub diagnostics: Vec<Diagnostic>,
}

pub(crate) struct DbAnalysisSession {
    db_mode: DbMode,
    connection: Option<DbConnection>,
    initialization_failure: Option<SessionFailure>,
    query_cache: HashMap<AnalysisCacheKey, CachedAnalysisResult>,
    #[cfg(test)]
    prepare_calls: usize,
}

#[derive(Clone, Debug)]
struct ProvenanceLookup {
    provenance: Option<ColumnProvenance>,
    base_nullable: Option<bool>,
}

#[derive(Clone, Debug)]
struct CachedAnalysisOutcome {
    result: CachedAnalysisResult,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug)]
struct CachedAnalysisResult {
    status: AnalysisStatus,
    db_mode: DbMode,
    parameters: Vec<ParameterMetadata>,
    result_columns: Vec<CachedResultColumnMetadata>,
    cardinality: Option<QueryCardinality>,
    schema_fingerprint: Option<String>,
}

#[derive(Clone, Debug)]
struct CachedResultColumnMetadata {
    name: String,
    pg_type_oid: Option<u32>,
    pg_type_name: Option<String>,
    nullable: Option<bool>,
    logical_type: LogicalType,
    provenance: Option<ColumnProvenance>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LogicalType {
    Boolean,
    Int16,
    Int32,
    Int64,
    Float32,
    Float64,
    Numeric,
    Oid,
    Bytes,
    Json,
    Record,
    Void,
    StringLike,
    Date,
    Timestamp,
    Timestamptz,
    Enum(Vec<String>),
    Array(Box<LogicalType>),
    Composite(Vec<(String, LogicalType)>),
    Unknown,
}

impl DbAnalysisSession {
    pub(crate) fn new(db_mode: DbMode) -> Self {
        Self {
            db_mode,
            connection: None,
            initialization_failure: None,
            query_cache: HashMap::new(),
            #[cfg(test)]
            prepare_calls: 0,
        }
    }

    pub(crate) fn analyze_query(
        &mut self,
        lowered: &LoweredQuery,
        parse: &ParseResult,
        sql_span: SourceSpan,
        runtime_profile: RuntimeProfile,
    ) -> DbAnalysisOutcome {
        if !matches!(lowered.status, LoweringStatus::Lowered)
            || !matches!(parse.status, ParseStatus::Parsed)
        {
            return DbAnalysisOutcome {
                result: DbAnalysisResult::not_run(self.db_mode),
                diagnostics: Vec::new(),
            };
        }

        let Some(sql) = lowered.sql.as_deref() else {
            return DbAnalysisOutcome {
                result: DbAnalysisResult::not_run(self.db_mode),
                diagnostics: Vec::new(),
            };
        };
        let Some(normalized_sql) = parse.normalized_sql.as_deref() else {
            return DbAnalysisOutcome {
                result: DbAnalysisResult::not_run(self.db_mode),
                diagnostics: Vec::new(),
            };
        };

        if matches!(self.db_mode, DbMode::OfflineCatalog) {
            return metadata_unavailable(
                self.db_mode,
                sql_span,
                "offline catalog analysis is not implemented in phase 3",
                vec!["Phase 3 only supports live/shadow PostgreSQL metadata analysis.".to_string()],
            );
        }

        let (db_version, schema_fingerprint) =
            match self.ensure_runtime_metadata(sql_span, parse.baseline) {
                Ok(metadata) => metadata,
                Err(outcome) => return outcome,
            };

        let cache_key = AnalysisCacheKey {
            normalized_sql: normalized_sql.to_string(),
            baseline: parse.baseline,
            db_mode: self.db_mode,
            db_version,
            schema_fingerprint,
        };

        if let Some(cached) = self.query_cache.get(&cache_key) {
            return DbAnalysisOutcome {
                result: project_cached_analysis_result(cached, runtime_profile),
                diagnostics: Vec::new(),
            };
        }

        let analysis = match self.describe_query(sql, sql_span) {
            Ok(analysis) => analysis,
            Err(outcome) => return outcome,
        };

        self.query_cache.insert(cache_key, analysis.result.clone());
        DbAnalysisOutcome {
            result: project_cached_analysis_result(&analysis.result, runtime_profile),
            diagnostics: analysis.diagnostics,
        }
    }

    fn ensure_runtime_metadata(
        &mut self,
        sql_span: SourceSpan,
        baseline: ParserBaseline,
    ) -> Result<(String, String), DbAnalysisOutcome> {
        if let Some(failure) = &self.initialization_failure {
            return Err(failure.clone().into_outcome(self.db_mode, sql_span));
        }

        if self.connection.is_none() {
            let config = match DbConnectionConfig::from_env() {
                Ok(config) => config,
                Err(detail) => {
                    let failure = SessionFailure {
                        kind: SessionFailureKind::Unavailable,
                        detail,
                    };
                    self.initialization_failure = Some(failure.clone());
                    return Err(failure.into_outcome(self.db_mode, sql_span));
                }
            };

            match DbConnection::connect(config) {
                Ok(connection) => self.connection = Some(connection),
                Err(failure) => {
                    self.initialization_failure = Some(failure.clone());
                    return Err(failure.into_outcome(self.db_mode, sql_span));
                }
            }
        }

        let connection = self
            .connection
            .as_mut()
            .expect("connection must exist after successful initialization");
        let db_version = connection.db_version.clone();
        let schema_fingerprint = match connection.schema_fingerprint() {
            Ok(schema_fingerprint) => schema_fingerprint,
            Err(error) => {
                return Err(error.into_outcome(
                    self.db_mode,
                    sql_span,
                    "database metadata is unavailable before query describe",
                    vec![format!(
                        "Parser baseline: {}",
                        parser_baseline_name(baseline)
                    )],
                ))
            }
        };

        Ok((db_version, schema_fingerprint))
    }

    fn describe_query(
        &mut self,
        sql: &str,
        sql_span: SourceSpan,
    ) -> Result<CachedAnalysisOutcome, DbAnalysisOutcome> {
        let connection = self
            .connection
            .as_mut()
            .expect("describe requires an initialized connection");
        let statement = match connection.prepare(sql) {
            Ok(statement) => statement,
            Err(error) => {
                return Err(error.into_outcome(
                    self.db_mode,
                    sql_span,
                    "database metadata describe failed",
                    vec!["The SQL parsed successfully, but PostgreSQL could not prepare it for metadata extraction.".to_string()],
                ))
            }
        };

        #[cfg(test)]
        {
            self.prepare_calls += 1;
        }

        let mut result_columns = Vec::with_capacity(statement.columns().len());
        let mut degrade_notes = Vec::new();

        for column in statement.columns() {
            let (provenance, nullable) = match (column.table_oid(), column.column_id()) {
                (Some(table_oid), Some(attribute_number)) => {
                    match connection.lookup_provenance(table_oid, attribute_number) {
                        Ok(lookup) => (lookup.provenance, lookup.base_nullable),
                        Err(detail) => {
                            degrade_notes.push(detail);
                            (None, None)
                        }
                    }
                }
                _ => (None, None),
            };

            result_columns.push(CachedResultColumnMetadata {
                name: column.name().to_string(),
                pg_type_oid: Some(column.type_().oid()),
                pg_type_name: Some(render_type_name(column.type_())),
                nullable,
                logical_type: logical_type_for_pg(column.type_()),
                provenance,
            });
        }

        let parameters = statement
            .params()
            .iter()
            .enumerate()
            .map(|(index, ty)| ParameterMetadata {
                position: index as u32 + 1,
                pg_type_oid: Some(ty.oid()),
                pg_type_name: Some(render_type_name(ty)),
            })
            .collect::<Vec<_>>();

        let status = if degrade_notes.is_empty() {
            AnalysisStatus::Succeeded
        } else {
            AnalysisStatus::PrecisionDegraded
        };

        let schema_fingerprint = connection
            .cached_schema_fingerprint()
            .map(ToOwned::to_owned);

        let result = CachedAnalysisResult {
            status,
            db_mode: self.db_mode,
            parameters,
            result_columns,
            cardinality: infer_cardinality(sql),
            schema_fingerprint,
        };

        if degrade_notes.is_empty() {
            Ok(CachedAnalysisOutcome {
                result,
                diagnostics: Vec::new(),
            })
        } else {
            let mut diagnostic = Diagnostic::new(
                DiagnosticCategory::AnalysisPrecisionDegraded,
                "database metadata was retrieved, but provenance lookup was incomplete",
                sql_span,
            );
            diagnostic.notes = degrade_notes;

            Ok(CachedAnalysisOutcome {
                result,
                diagnostics: vec![diagnostic],
            })
        }
    }

    #[cfg(test)]
    fn prepare_call_count(&self) -> usize {
        self.prepare_calls
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct AnalysisCacheKey {
    normalized_sql: String,
    baseline: ParserBaseline,
    db_mode: DbMode,
    db_version: String,
    schema_fingerprint: String,
}

struct DbConnection {
    runtime: Runtime,
    client: Client,
    _connection_task: JoinHandle<Result<(), tokio_postgres::Error>>,
    config: DbConnectionConfig,
    db_version: String,
    schema_fingerprint: Option<String>,
    provenance_cache: HashMap<(u32, i16), Result<ProvenanceLookup, String>>,
}

impl DbConnection {
    fn connect(config: DbConnectionConfig) -> Result<Self, SessionFailure> {
        if config.timeout.is_zero() {
            return Err(SessionFailure {
                kind: SessionFailureKind::TimedOut,
                detail: format!(
                    "connecting to PostgreSQL exceeded {}ms",
                    config.timeout.as_millis()
                ),
            });
        }

        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| SessionFailure {
                kind: SessionFailureKind::Unavailable,
                detail: format!("failed to initialize the DB runtime: {error}"),
            })?;

        let mut pg_config = tokio_postgres::Config::new();
        pg_config.host(config.host.as_str());
        pg_config.port(config.port);
        pg_config.user(config.user.as_str());
        pg_config.password(config.password.as_str());
        pg_config.dbname(config.database.as_str());
        pg_config.connect_timeout(config.timeout);

        let (client, connection) = match runtime.block_on(async {
            tokio::time::timeout(config.timeout, pg_config.connect(NoTls)).await
        }) {
            Ok(Ok(pair)) => pair,
            Ok(Err(error)) => {
                return Err(SessionFailure {
                    kind: SessionFailureKind::Unavailable,
                    detail: format!("failed to connect to PostgreSQL: {error}"),
                })
            }
            Err(_) => {
                return Err(SessionFailure {
                    kind: SessionFailureKind::TimedOut,
                    detail: format!(
                        "connecting to PostgreSQL exceeded {}ms",
                        config.timeout.as_millis()
                    ),
                })
            }
        };

        let connection_task = runtime.spawn(connection);

        let mut db_connection = Self {
            runtime,
            client,
            _connection_task: connection_task,
            config,
            db_version: String::new(),
            schema_fingerprint: None,
            provenance_cache: HashMap::new(),
        };

        db_connection.configure_session()?;
        db_connection.db_version = db_connection.fetch_db_version()?;

        Ok(db_connection)
    }

    fn configure_session(&mut self) -> Result<(), SessionFailure> {
        let search_path = render_search_path(self.config.search_path.as_slice());
        let statement_timeout = self.config.timeout.as_millis();
        let sql = format!(
            "set default_transaction_read_only = on; set statement_timeout = {statement_timeout}; set search_path to {search_path};"
        );

        self.run_client_operation(
            self.client.batch_execute(sql.as_str()),
            "configure the analysis session",
        )
        .map_err(SessionFailure::from)
    }

    fn fetch_db_version(&mut self) -> Result<String, SessionFailure> {
        let row = self
            .run_client_operation(
                self.client.query_one(DB_VERSION_QUERY, &[]),
                "read the PostgreSQL server version",
            )
            .map_err(SessionFailure::from)?;

        Ok(row.get::<_, String>(0))
    }

    fn schema_fingerprint(&mut self) -> Result<String, DbOperationError> {
        if let Some(schema_fingerprint) = &self.schema_fingerprint {
            return Ok(schema_fingerprint.clone());
        }

        let rows = self.run_client_operation(
            self.client.query(SCHEMA_FINGERPRINT_QUERY, &[]),
            "read schema metadata for the cache fingerprint",
        )?;

        let mut hasher = Sha256::new();
        hasher.update(self.db_version.as_bytes());
        hasher.update(b"\n");
        hasher.update(render_search_path(self.config.search_path.as_slice()).as_bytes());
        hasher.update(b"\n");

        for row in rows {
            let nspname: String = row.get(0);
            let relname: String = row.get(1);
            let relkind: String = row.get(2);
            let attnum: String = row.get(3);
            let attname: String = row.get(4);
            let typname: String = row.get(5);
            let attnotnull: String = row.get(6);

            hasher.update(nspname.as_bytes());
            hasher.update(b"|");
            hasher.update(relname.as_bytes());
            hasher.update(b"|");
            hasher.update(relkind.as_bytes());
            hasher.update(b"|");
            hasher.update(attnum.as_bytes());
            hasher.update(b"|");
            hasher.update(attname.as_bytes());
            hasher.update(b"|");
            hasher.update(typname.as_bytes());
            hasher.update(b"|");
            hasher.update(attnotnull.as_bytes());
            hasher.update(b"\n");
        }

        let fingerprint = format!("{:x}", hasher.finalize());
        self.schema_fingerprint = Some(fingerprint.clone());
        Ok(fingerprint)
    }

    fn cached_schema_fingerprint(&self) -> Option<&str> {
        self.schema_fingerprint.as_deref()
    }

    fn prepare(&mut self, sql: &str) -> Result<Statement, DbOperationError> {
        self.run_client_operation(
            self.client.prepare(sql),
            "prepare the SQL for metadata analysis",
        )
    }

    fn lookup_provenance(
        &mut self,
        table_oid: u32,
        attribute_number: i16,
    ) -> Result<ProvenanceLookup, String> {
        if let Some(cached) = self.provenance_cache.get(&(table_oid, attribute_number)) {
            return cached.clone();
        }

        let row = self.run_client_operation(
            self.client
                .query_opt(PROVENANCE_QUERY, &[&table_oid, &attribute_number]),
            "resolve result-column provenance",
        );

        let provenance = match row {
            Ok(Some(row)) => Ok(ProvenanceLookup {
                provenance: Some(ColumnProvenance {
                    schema_name: Some(row.get::<_, String>(0)),
                    table_name: Some(row.get::<_, String>(1)),
                    column_name: Some(row.get::<_, String>(2)),
                    table_oid: Some(table_oid),
                    attribute_number: Some(attribute_number),
                }),
                base_nullable: Some(!row.get::<_, bool>(3)),
            }),
            Ok(None) => Err(format!(
                "No pg_attribute entry was found for relation OID {table_oid} attribute {attribute_number}."
            )),
            Err(error) => Err(error.detail),
        };

        self.provenance_cache
            .insert((table_oid, attribute_number), provenance.clone());
        provenance
    }

    fn run_client_operation<T, F>(
        &self,
        future: F,
        action: &'static str,
    ) -> Result<T, DbOperationError>
    where
        F: Future<Output = Result<T, tokio_postgres::Error>>,
    {
        let timeout = self.config.timeout;
        match self
            .runtime
            .block_on(async { tokio::time::timeout(timeout, future).await })
        {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(error)) => Err(DbOperationError {
                kind: SessionFailureKind::Unavailable,
                detail: format!("PostgreSQL failed to {action}: {error}"),
            }),
            Err(_) => Err(DbOperationError {
                kind: SessionFailureKind::TimedOut,
                detail: format!(
                    "PostgreSQL timed out while trying to {action} after {}ms",
                    timeout.as_millis()
                ),
            }),
        }
    }
}

#[derive(Clone)]
struct DbConnectionConfig {
    host: String,
    port: u16,
    user: String,
    password: String,
    database: String,
    timeout: Duration,
    search_path: Vec<String>,
}

impl DbConnectionConfig {
    fn from_env() -> Result<Self, String> {
        let host = env::var("PGHOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());
        let port = match env::var("PGPORT") {
            Ok(raw) => raw
                .parse::<u16>()
                .map_err(|error| format!("invalid PGPORT value `{raw}`: {error}"))?,
            Err(_) => DEFAULT_PORT,
        };
        let user = env::var("PGUSER").unwrap_or_else(|_| DEFAULT_USER.to_string());
        let password = env::var("PGPASSWORD").unwrap_or_else(|_| DEFAULT_PASSWORD.to_string());
        let database = env::var("PGDATABASE").unwrap_or_else(|_| DEFAULT_DATABASE.to_string());
        let timeout = match env::var("SQL_ANALYZER_DB_TIMEOUT_MS") {
            Ok(raw) => {
                let timeout_ms = raw.parse::<u64>().map_err(|error| {
                    format!("invalid SQL_ANALYZER_DB_TIMEOUT_MS value `{raw}`: {error}")
                })?;
                Duration::from_millis(timeout_ms)
            }
            Err(_) => Duration::from_millis(DEFAULT_TIMEOUT_MS),
        };
        let search_path = parse_search_path(
            env::var("SQL_ANALYZER_DB_SEARCH_PATH")
                .unwrap_or_else(|_| DEFAULT_SEARCH_PATH.join(",")),
        )?;

        Ok(Self {
            host,
            port,
            user,
            password,
            database,
            timeout,
            search_path,
        })
    }
}

#[derive(Clone)]
struct DbOperationError {
    kind: SessionFailureKind,
    detail: String,
}

impl DbOperationError {
    fn into_outcome(
        self,
        db_mode: DbMode,
        sql_span: SourceSpan,
        message: &'static str,
        mut notes: Vec<String>,
    ) -> DbAnalysisOutcome {
        notes.push(self.detail);

        match self.kind {
            SessionFailureKind::TimedOut => analysis_timeout(db_mode, sql_span, message, notes),
            SessionFailureKind::Unavailable => {
                metadata_unavailable(db_mode, sql_span, message, notes)
            }
        }
    }
}

impl From<DbOperationError> for SessionFailure {
    fn from(value: DbOperationError) -> Self {
        Self {
            kind: value.kind,
            detail: value.detail,
        }
    }
}

#[derive(Clone)]
struct SessionFailure {
    kind: SessionFailureKind,
    detail: String,
}

impl SessionFailure {
    fn into_outcome(self, db_mode: DbMode, sql_span: SourceSpan) -> DbAnalysisOutcome {
        match self.kind {
            SessionFailureKind::TimedOut => analysis_timeout(
                db_mode,
                sql_span,
                "database metadata analysis timed out",
                vec![self.detail],
            ),
            SessionFailureKind::Unavailable => metadata_unavailable(
                db_mode,
                sql_span,
                "database metadata is unavailable",
                vec![self.detail],
            ),
        }
    }
}

#[derive(Clone, Copy)]
enum SessionFailureKind {
    TimedOut,
    Unavailable,
}

fn metadata_unavailable(
    db_mode: DbMode,
    sql_span: SourceSpan,
    message: &'static str,
    notes: Vec<String>,
) -> DbAnalysisOutcome {
    let mut diagnostic =
        Diagnostic::new(DiagnosticCategory::DbMetadataUnavailable, message, sql_span);
    diagnostic.notes = notes;

    DbAnalysisOutcome {
        result: DbAnalysisResult {
            status: AnalysisStatus::DbMetadataUnavailable,
            db_mode,
            parameters: Vec::new(),
            result_columns: Vec::new(),
            cardinality: None,
            schema_fingerprint: None,
        },
        diagnostics: vec![diagnostic],
    }
}

fn analysis_timeout(
    db_mode: DbMode,
    sql_span: SourceSpan,
    message: &'static str,
    notes: Vec<String>,
) -> DbAnalysisOutcome {
    let mut diagnostic = Diagnostic::new(DiagnosticCategory::AnalysisTimeout, message, sql_span);
    diagnostic.notes = notes;

    DbAnalysisOutcome {
        result: DbAnalysisResult {
            status: AnalysisStatus::TimedOut,
            db_mode,
            parameters: Vec::new(),
            result_columns: Vec::new(),
            cardinality: None,
            schema_fingerprint: None,
        },
        diagnostics: vec![diagnostic],
    }
}

fn infer_cardinality(sql: &str) -> Option<QueryCardinality> {
    let normalized = sql.trim_start().to_ascii_uppercase();

    if normalized.starts_with("SELECT ") {
        Some(QueryCardinality::ZeroOrMore)
    } else if (normalized.starts_with("INSERT ")
        || normalized.starts_with("UPDATE ")
        || normalized.starts_with("DELETE "))
        && normalized.contains(" RETURNING ")
    {
        Some(QueryCardinality::ReturningMany)
    } else {
        None
    }
}

fn project_cached_analysis_result(
    cached: &CachedAnalysisResult,
    runtime_profile: RuntimeProfile,
) -> DbAnalysisResult {
    DbAnalysisResult {
        status: cached.status,
        db_mode: cached.db_mode,
        parameters: cached.parameters.clone(),
        result_columns: cached
            .result_columns
            .iter()
            .map(|column| ResultColumnMetadata {
                name: column.name.clone(),
                pg_type_oid: column.pg_type_oid,
                pg_type_name: column.pg_type_name.clone(),
                nullable: column.nullable,
                ts_type: Some(project_logical_type(&column.logical_type, runtime_profile)),
                provenance: column.provenance.clone(),
            })
            .collect(),
        cardinality: cached.cardinality,
        schema_fingerprint: cached.schema_fingerprint.clone(),
    }
}

fn logical_type_for_pg(ty: &Type) -> LogicalType {
    match ty.kind() {
        Kind::Simple | Kind::Pseudo => match ty.name() {
            "bool" => LogicalType::Boolean,
            "int2" => LogicalType::Int16,
            "int4" => LogicalType::Int32,
            "int8" => LogicalType::Int64,
            "float4" => LogicalType::Float32,
            "float8" => LogicalType::Float64,
            "numeric" => LogicalType::Numeric,
            "oid" => LogicalType::Oid,
            "bytea" => LogicalType::Bytes,
            "json" | "jsonb" => LogicalType::Json,
            "record" => LogicalType::Record,
            "void" => LogicalType::Void,
            "date" => LogicalType::Date,
            "timestamp" => LogicalType::Timestamp,
            "timestamptz" => LogicalType::Timestamptz,
            "bpchar" | "char" | "varchar" | "text" | "name" | "uuid" | "time" | "timetz"
            | "interval" | "inet" | "cidr" | "macaddr" | "macaddr8" | "xml" | "bit" | "varbit"
            | "pg_lsn" => LogicalType::StringLike,
            _ => LogicalType::Unknown,
        },
        Kind::Enum(labels) => LogicalType::Enum(labels.to_vec()),
        Kind::Array(element) => LogicalType::Array(Box::new(logical_type_for_pg(element))),
        Kind::Domain(inner) => logical_type_for_pg(inner),
        Kind::Composite(fields) => {
            if fields.is_empty() {
                LogicalType::Record
            } else {
                LogicalType::Composite(
                    fields
                        .iter()
                        .map(|field| (field.name().to_string(), logical_type_for_pg(field.type_())))
                        .collect(),
                )
            }
        }
        Kind::Range(_) | Kind::Multirange(_) => LogicalType::Unknown,
        _ => LogicalType::Unknown,
    }
}

fn project_logical_type(ty: &LogicalType, runtime_profile: RuntimeProfile) -> String {
    match ty {
        LogicalType::Boolean => "boolean".to_string(),
        LogicalType::Int16
        | LogicalType::Int32
        | LogicalType::Float32
        | LogicalType::Float64
        | LogicalType::Oid => "number".to_string(),
        LogicalType::Int64 | LogicalType::Numeric => match runtime_profile {
            RuntimeProfile::WaddlerNodePostgresDefault | RuntimeProfile::PostgresJsDefault => {
                "string".to_string()
            }
        },
        LogicalType::Bytes => "Uint8Array".to_string(),
        LogicalType::Json => "unknown".to_string(),
        LogicalType::Record => "Record<string, unknown>".to_string(),
        LogicalType::Void => "void".to_string(),
        LogicalType::StringLike => "string".to_string(),
        LogicalType::Date | LogicalType::Timestamp | LogicalType::Timestamptz => {
            match runtime_profile {
                RuntimeProfile::WaddlerNodePostgresDefault | RuntimeProfile::PostgresJsDefault => {
                    "Date".to_string()
                }
            }
        }
        LogicalType::Enum(labels) => {
            if labels.is_empty() {
                "string".to_string()
            } else {
                labels
                    .iter()
                    .map(|label| format!("'{}'", label.replace('\'', "\\'")))
                    .collect::<Vec<_>>()
                    .join(" | ")
            }
        }
        LogicalType::Array(element) => {
            format!(
                "{}[]",
                projected_array_element_type(element, runtime_profile)
            )
        }
        LogicalType::Composite(fields) => {
            if fields.is_empty() {
                "Record<string, unknown>".to_string()
            } else {
                let members = fields
                    .iter()
                    .map(|(name, field_type)| {
                        format!(
                            "{name}: {}",
                            project_logical_type(field_type, runtime_profile)
                        )
                    })
                    .collect::<Vec<_>>();
                format!("{{ {} }}", members.join("; "))
            }
        }
        LogicalType::Unknown => "unknown".to_string(),
    }
}

fn projected_array_element_type(ty: &LogicalType, runtime_profile: RuntimeProfile) -> String {
    let ts_type = project_logical_type(ty, runtime_profile);
    if ts_type.contains('|') || ts_type.contains('&') {
        format!("({ts_type})")
    } else {
        ts_type
    }
}

fn render_type_name(ty: &Type) -> String {
    if ty.schema() == "pg_catalog" {
        ty.name().to_string()
    } else {
        format!("{}.{}", ty.schema(), ty.name())
    }
}

fn render_search_path(entries: &[String]) -> String {
    entries
        .iter()
        .map(|entry| quote_identifier(entry))
        .collect::<Vec<_>>()
        .join(", ")
}

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn parse_search_path(raw: String) -> Result<Vec<String>, String> {
    let mut entries = raw
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();

    if entries.is_empty() {
        entries = DEFAULT_SEARCH_PATH
            .iter()
            .map(|entry| (*entry).to_string())
            .collect();
    }

    for entry in &entries {
        if entry == "$user" {
            continue;
        }

        let mut chars = entry.chars();
        let Some(first) = chars.next() else {
            return Err("search_path entries must not be empty".to_string());
        };

        if !(first == '_' || first.is_ascii_alphabetic()) {
            return Err(format!(
                "search_path entry `{entry}` is not a simple SQL identifier"
            ));
        }

        if !chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric()) {
            return Err(format!(
                "search_path entry `{entry}` is not a simple SQL identifier"
            ));
        }
    }

    Ok(entries)
}

fn parser_baseline_name(baseline: ParserBaseline) -> &'static str {
    match baseline {
        ParserBaseline::Pg17 => "pg17",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::OnceLock;

    use crate::{ParseResult, ParseStatus, ParserBaseline, SourceSpan, SqlIr};

    fn span(start: u32, end: u32) -> SourceSpan {
        SourceSpan::new(start, end)
    }

    fn parsed_result(normalized_sql: &str) -> ParseResult {
        ParseResult {
            status: ParseStatus::Parsed,
            baseline: ParserBaseline::Pg17,
            normalized_sql: Some(normalized_sql.to_string()),
            fingerprint: Some("phase3-test".to_string()),
            detail: None,
        }
    }

    fn lowered_query(sql: &str) -> LoweredQuery {
        LoweredQuery {
            status: LoweringStatus::Lowered,
            sql: Some(sql.to_string()),
            positional_params: Vec::new(),
            source_map: Vec::new(),
            ir: SqlIr::default(),
        }
    }

    fn ensure_test_fixture() -> bool {
        static SETUP: OnceLock<bool> = OnceLock::new();

        *SETUP.get_or_init(|| {
            env::set_var("PGHOST", DEFAULT_HOST);
            env::set_var("PGPORT", DEFAULT_PORT.to_string());
            env::set_var("PGUSER", DEFAULT_USER);
            env::set_var("PGPASSWORD", DEFAULT_PASSWORD);
            env::set_var("PGDATABASE", DEFAULT_DATABASE);
            env::set_var("SQL_ANALYZER_DB_SEARCH_PATH", "phase3_fixture,public");
            env::set_var("SQL_ANALYZER_DB_TIMEOUT_MS", DEFAULT_TIMEOUT_MS.to_string());

            let runtime = match Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(_) => return false,
            };

            runtime.block_on(async {
                let mut config = tokio_postgres::Config::new();
                config.host(DEFAULT_HOST);
                config.port(DEFAULT_PORT);
                config.user(DEFAULT_USER);
                config.password(DEFAULT_PASSWORD);
                config.dbname(DEFAULT_DATABASE);
                config.connect_timeout(Duration::from_millis(DEFAULT_TIMEOUT_MS));

                let Ok((client, connection)) = config.connect(NoTls).await else {
                    return false;
                };

                tokio::spawn(async move {
                    let _ = connection.await;
                });

                client
                    .batch_execute(
                        r#"
                            create schema if not exists phase3_fixture;
                            do $$
                            begin
                              if not exists (
                                select 1
                                from pg_catalog.pg_type
                                join pg_catalog.pg_namespace
                                  on pg_namespace.oid = pg_type.typnamespace
                                where pg_namespace.nspname = 'phase3_fixture'
                                  and pg_type.typname = 'phase3_role'
                              ) then
                                create type phase3_fixture.phase3_role as enum ('admin', 'member');
                              end if;
                            end
                            $$;
                            create table if not exists phase3_fixture.users (
                                id bigserial primary key,
                                email text not null,
                                manager_id bigint,
                                role phase3_fixture.phase3_role not null
                            );
                            create table if not exists phase3_fixture.posts (
                                id bigserial primary key,
                                user_id bigint not null references phase3_fixture.users(id),
                                title text not null
                            );
                            "#,
                    )
                    .await
                    .is_ok()
            })
        })
    }

    #[test]
    fn parse_search_path_rejects_complex_entries() {
        let error = parse_search_path("public, foo-bar".to_string())
            .expect_err("complex search_path entries should be rejected");
        assert!(error.contains("foo-bar"));
    }

    #[test]
    fn projects_runtime_sensitive_logical_types() {
        assert_eq!(
            project_logical_type(
                &LogicalType::Int64,
                RuntimeProfile::WaddlerNodePostgresDefault
            ),
            "string"
        );
        assert_eq!(
            project_logical_type(&LogicalType::Numeric, RuntimeProfile::PostgresJsDefault),
            "string"
        );
        assert_eq!(
            project_logical_type(
                &LogicalType::Date,
                RuntimeProfile::WaddlerNodePostgresDefault
            ),
            "Date"
        );
        assert_eq!(
            project_logical_type(&LogicalType::Timestamptz, RuntimeProfile::PostgresJsDefault,),
            "Date"
        );
    }

    #[test]
    fn reuses_cached_metadata_for_duplicate_queries_within_one_run() {
        if !ensure_test_fixture() {
            return;
        }

        let mut session = DbAnalysisSession::new(DbMode::ShadowDb);
        let lowered = lowered_query("select id from users where id = $1");
        let parse = parsed_result("select id from users where id = $1");

        let first = session.analyze_query(
            &lowered,
            &parse,
            span(0, 31),
            RuntimeProfile::WaddlerNodePostgresDefault,
        );
        let second = session.analyze_query(
            &lowered,
            &parse,
            span(32, 63),
            RuntimeProfile::PostgresJsDefault,
        );

        assert!(matches!(first.result.status, AnalysisStatus::Succeeded));
        assert!(matches!(second.result.status, AnalysisStatus::Succeeded));
        assert_eq!(session.prepare_call_count(), 1);
    }

    #[test]
    fn client_side_timeout_classification_is_reported() {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime should build");

        let future = async {
            tokio::time::sleep(Duration::from_millis(25)).await;
            Ok::<(), tokio_postgres::Error>(())
        };

        let outcome = match runtime
            .block_on(async { tokio::time::timeout(Duration::from_millis(1), future).await })
        {
            Ok(Ok(())) => panic!("future should time out"),
            Ok(Err(_)) => panic!("future should not fail"),
            Err(_) => analysis_timeout(
                DbMode::ShadowDb,
                span(0, 10),
                "database metadata analysis timed out",
                vec!["synthetic timeout".to_string()],
            ),
        };

        assert!(matches!(outcome.result.status, AnalysisStatus::TimedOut));
        assert_eq!(
            outcome.diagnostics[0].category,
            DiagnosticCategory::AnalysisTimeout
        );
    }
}
