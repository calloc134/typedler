use std::env;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::runtime::Builder;
use tokio_postgres::NoTls;
use typedler_core::{
    analyze, AnalysisStatus, AnalyzeRequest, DbMode, DiagnosticCategory, FrontendExpr, HostKind,
    Interpolation, LiteralExpr, LiteralValue, NumberLiteral, ParseStatus, QueryAnalysis,
    QueryCandidate, QueryCardinality, QueryEntrypoint, RuntimeProfile, SourceFile, SourceLanguage,
    SourceSpan, StaticValue, TagEntrypoint, TemplateChunk, TemplateLiteral, PROTOCOL_VERSION,
};

fn span(start: u32, end: u32) -> SourceSpan {
    SourceSpan::new(start, end)
}

fn string_expr(value: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Literal(LiteralExpr {
        value: StaticValue::Literal(LiteralValue::String(value.to_string())),
        span: source_span,
    })
}

fn number_expr(raw: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Literal(LiteralExpr {
        value: StaticValue::Literal(LiteralValue::Number(NumberLiteral {
            raw: raw.to_string(),
        })),
        span: source_span,
    })
}

fn template(
    quasis: Vec<(&str, SourceSpan)>,
    interpolations: Vec<(FrontendExpr, SourceSpan)>,
) -> TemplateLiteral {
    TemplateLiteral {
        quasis: quasis
            .into_iter()
            .map(|(cooked, source_span)| TemplateChunk {
                cooked: cooked.to_string(),
                raw: cooked.to_string(),
                span: source_span,
            })
            .collect(),
        interpolations: interpolations
            .into_iter()
            .enumerate()
            .map(|(index, (expression, source_span))| Interpolation {
                index: index as u32,
                static_value: match &expression {
                    FrontendExpr::Literal(literal) => Some(literal.value.clone()),
                    _ => None,
                },
                expression,
                span: source_span,
            })
            .collect(),
    }
}

fn analyze_templates(db_mode: DbMode, templates: Vec<TemplateLiteral>) -> Vec<QueryAnalysis> {
    let request = AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "src/phase3.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:phase3".to_string()),
        },
        db_mode,
        candidates: templates
            .into_iter()
            .enumerate()
            .map(|(index, template)| QueryCandidate {
                id: format!("candidate-{index}"),
                host: HostKind::Waddler,
                runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
                entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
                    name: "sql".to_string(),
                    span: span(0, 3),
                    helper_receiver: None,
                }),
                annotation_site: None,
                sql_span: span(0, 240),
                template,
            })
            .collect(),
    };

    analyze(request)
        .expect("phase3 request should validate")
        .results
}

fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    static ENV_LOCK: Mutex<()> = Mutex::new(());
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct ScopedEnvVar {
    key: &'static str,
    previous: Option<String>,
}

impl ScopedEnvVar {
    fn set(key: &'static str, value: &str) -> Self {
        let previous = env::var(key).ok();
        env::set_var(key, value);
        Self { key, previous }
    }
}

impl Drop for ScopedEnvVar {
    fn drop(&mut self) {
        match &self.previous {
            Some(previous) => env::set_var(self.key, previous),
            None => env::remove_var(self.key),
        }
    }
}

fn ensure_pg_fixture() -> bool {
    static SETUP: OnceLock<bool> = OnceLock::new();

    *SETUP.get_or_init(|| {
        env::set_var("PGHOST", "127.0.0.1");
        env::set_var("PGPORT", "55432");
        env::set_var("PGUSER", "sql_lint");
        env::set_var("PGPASSWORD", "sql_lint");
        env::set_var("PGDATABASE", "sql_lint");
        env::set_var("SQL_ANALYZER_DB_TIMEOUT_MS", "1500");
        env::set_var("SQL_ANALYZER_DB_SEARCH_PATH", "phase3_fixture,public");

        let runtime = match Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime,
            Err(_) => return false,
        };

        runtime.block_on(async {
            let mut config = tokio_postgres::Config::new();
            config.host("127.0.0.1");
            config.port(55432);
            config.user("sql_lint");
            config.password("sql_lint");
            config.dbname("sql_lint");
            config.connect_timeout(Duration::from_millis(1500));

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
fn collects_parameter_result_and_provenance_metadata_for_left_join_select() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let mut results = analyze_templates(
        DbMode::ShadowDb,
        vec![template(
            vec![
                (
                    "select u.id, p.title from users u left join posts p on p.user_id = u.id where u.id = ",
                    span(0, 90),
                ),
                ("", span(91, 91)),
            ],
            vec![(number_expr("1", span(90, 91)), span(90, 91))],
        )],
    );

    let result = results.pop().expect("one analysis result");
    assert!(matches!(result.parse.status, ParseStatus::Parsed));
    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.analysis.parameters.len(), 1);
    assert_eq!(
        result.analysis.parameters[0].pg_type_name.as_deref(),
        Some("int8")
    );
    assert_eq!(result.analysis.result_columns.len(), 2);
    assert_eq!(result.analysis.result_columns[0].name, "id");
    assert_eq!(
        result.analysis.result_columns[0]
            .provenance
            .as_ref()
            .and_then(|provenance| provenance.schema_name.as_deref()),
        Some("phase3_fixture")
    );
    assert_eq!(
        result.analysis.result_columns[0]
            .provenance
            .as_ref()
            .and_then(|provenance| provenance.table_name.as_deref()),
        Some("users")
    );
    assert_eq!(
        result.analysis.result_columns[1]
            .provenance
            .as_ref()
            .and_then(|provenance| provenance.table_name.as_deref()),
        Some("posts")
    );
    assert_eq!(
        result.analysis.cardinality,
        Some(QueryCardinality::ZeroOrMore)
    );
}

#[test]
fn collects_returning_metadata_for_insert_returning() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let mut results = analyze_templates(
        DbMode::ShadowDb,
        vec![template(
            vec![
                (
                    "insert into users (email, manager_id, role) values (",
                    span(0, 54),
                ),
                (", ", span(55, 57)),
                (", ", span(58, 60)),
                (") returning id, role", span(61, 82)),
            ],
            vec![
                (string_expr("alice@example.com", span(54, 55)), span(54, 55)),
                (number_expr("1", span(57, 58)), span(57, 58)),
                (string_expr("admin", span(60, 61)), span(60, 61)),
            ],
        )],
    );

    let result = results.pop().expect("one analysis result");
    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.analysis.parameters.len(), 3);
    assert_eq!(
        result.analysis.parameters[0].pg_type_name.as_deref(),
        Some("text")
    );
    assert_eq!(
        result.analysis.parameters[1].pg_type_name.as_deref(),
        Some("int8")
    );
    assert_eq!(
        result.analysis.parameters[2].pg_type_name.as_deref(),
        Some("phase3_fixture.phase3_role")
    );
    assert_eq!(result.analysis.result_columns.len(), 2);
    assert_eq!(
        result.analysis.result_columns[1].pg_type_name.as_deref(),
        Some("phase3_fixture.phase3_role")
    );
    assert_eq!(result.analysis.cardinality, Some(QueryCardinality::One));
}

#[test]
fn collects_json_and_enum_array_result_types() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let results = analyze_templates(
        DbMode::ShadowDb,
        vec![
            template(
                vec![
                    (
                        "select json_build_object('id', u.id) as payload from users u where u.id = ",
                        span(0, 79),
                    ),
                    ("", span(80, 80)),
                ],
                vec![(number_expr("1", span(79, 80)), span(79, 80))],
            ),
            template(
                vec![
                    (
                        "select array[u.role] as roles from users u where u.id = ",
                        span(0, 60),
                    ),
                    ("", span(61, 61)),
                ],
                vec![(number_expr("1", span(60, 61)), span(60, 61))],
            ),
        ],
    );

    assert_eq!(
        results[0].analysis.result_columns[0]
            .pg_type_name
            .as_deref(),
        Some("json")
    );
    assert_eq!(
        results[1].analysis.result_columns[0]
            .pg_type_name
            .as_deref(),
        Some("phase3_fixture._phase3_role")
    );
}

#[test]
fn projects_runtime_sensitive_result_types_from_db_metadata() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let mut results = analyze_templates(
        DbMode::ShadowDb,
        vec![template(
            vec![(
                "select 1::bigint as total, 1.25::numeric as price, '2026-03-11'::date as created_on, now()::timestamptz as created_at",
                span(0, 124),
            )],
            vec![],
        )],
    );

    let result = results.pop().expect("one analysis result");
    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(
        result.analysis.result_columns[0].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(
        result.analysis.result_columns[1].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(
        result.analysis.result_columns[2].ts_type.as_deref(),
        Some("Date")
    );
    assert_eq!(
        result.analysis.result_columns[3].ts_type.as_deref(),
        Some("Date")
    );
}

#[test]
fn offline_catalog_mode_returns_explicit_metadata_unavailable() {
    let _env_guard = env_lock();

    let mut results = analyze_templates(
        DbMode::OfflineCatalog,
        vec![template(
            vec![
                ("select * from users where id = ", span(0, 31)),
                ("", span(32, 32)),
            ],
            vec![(number_expr("1", span(31, 32)), span(31, 32))],
        )],
    );

    let result = results.pop().expect("one analysis result");
    assert!(matches!(result.parse.status, ParseStatus::Parsed));
    assert!(matches!(
        result.analysis.status,
        AnalysisStatus::DbMetadataUnavailable
    ));
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::DbMetadataUnavailable
    );
}

#[test]
fn keeps_analysis_not_run_when_parse_did_not_succeed() {
    let _env_guard = env_lock();

    let mut results = analyze_templates(
        DbMode::ShadowDb,
        vec![template(
            vec![("select * from users where", span(0, 25))],
            vec![],
        )],
    );

    let result = results.pop().expect("one analysis result");
    assert!(matches!(
        result.parse.status,
        ParseStatus::UnsupportedSqlSyntax
    ));
    assert!(matches!(result.analysis.status, AnalysisStatus::NotRun));
    assert_eq!(result.analysis.parameters.len(), 0);
    assert_eq!(result.analysis.result_columns.len(), 0);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::UnsupportedSqlSyntax
    );
}

#[test]
fn reports_pipeline_timeout_when_db_connection_cannot_start_within_budget() {
    let _env_guard = env_lock();

    let _host = ScopedEnvVar::set("PGHOST", "127.0.0.1");
    let _port = ScopedEnvVar::set("PGPORT", "55432");
    let _user = ScopedEnvVar::set("PGUSER", "sql_lint");
    let _password = ScopedEnvVar::set("PGPASSWORD", "sql_lint");
    let _database = ScopedEnvVar::set("PGDATABASE", "sql_lint");
    let _search_path = ScopedEnvVar::set("SQL_ANALYZER_DB_SEARCH_PATH", "phase3_fixture,public");
    let _timeout = ScopedEnvVar::set("SQL_ANALYZER_DB_TIMEOUT_MS", "0");

    let mut results = analyze_templates(
        DbMode::ShadowDb,
        vec![template(
            vec![
                ("select * from users where id = ", span(0, 31)),
                ("", span(32, 32)),
            ],
            vec![(number_expr("1", span(31, 32)), span(31, 32))],
        )],
    );

    let result = results.pop().expect("one analysis result");
    assert!(matches!(result.parse.status, ParseStatus::Parsed));
    assert!(matches!(result.analysis.status, AnalysisStatus::TimedOut));
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::AnalysisTimeout
    );
}
