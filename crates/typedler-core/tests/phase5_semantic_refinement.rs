use std::env;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::runtime::Builder;
use tokio_postgres::NoTls;
use typedler_core::{
    analyze, AnalysisStatus, AnalyzeRequest, DbMode, FrontendExpr, HostKind, Interpolation,
    LiteralExpr, LiteralValue, NumberLiteral, ParseStatus, QueryAnalysis, QueryCandidate,
    QueryCardinality, QueryEntrypoint, RuntimeProfile, SourceFile, SourceLanguage, SourceSpan,
    StaticValue, TagEntrypoint, TemplateChunk, TemplateLiteral, PROTOCOL_VERSION,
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

fn analyze_templates(templates: Vec<TemplateLiteral>) -> Vec<QueryAnalysis> {
    let request = AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "src/phase5.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:phase5".to_string()),
        },
        db_mode: DbMode::ShadowDb,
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
                sql_span: span(0, 320),
                template,
            })
            .collect(),
    };

    analyze(request)
        .expect("phase5 request should validate")
        .results
}

fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    static ENV_LOCK: Mutex<()> = Mutex::new(());
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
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
fn refines_left_join_nullability_and_where_renarrowing() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let results = analyze_templates(vec![
        template(
            vec![
                (
                    "select u.id, p.title from users u left join posts p on p.user_id = u.id where u.id = ",
                    span(0, 90),
                ),
                ("", span(91, 91)),
            ],
            vec![(number_expr("1", span(90, 91)), span(90, 91))],
        ),
        template(
            vec![(
                "select p.title from users u left join posts p on p.user_id = u.id where p.title is not null",
                span(0, 95),
            )],
            vec![],
        ),
    ]);

    assert!(matches!(results[0].parse.status, ParseStatus::Parsed));
    assert!(matches!(
        results[0].analysis.status,
        AnalysisStatus::Succeeded
    ));
    assert_eq!(results[0].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[0].analysis.result_columns[0].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(results[0].analysis.result_columns[1].nullable, Some(true));
    assert_eq!(
        results[0].analysis.result_columns[1].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(
        results[0].analysis.cardinality,
        Some(QueryCardinality::ZeroOrMore)
    );

    assert_eq!(results[1].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[1].analysis.result_columns[0].ts_type.as_deref(),
        Some("string")
    );
}

#[test]
fn refines_coalesce_aggregates_json_and_enum_arrays() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let results = analyze_templates(vec![
        template(
            vec![
                (
                    "select coalesce(max(p.title), 'untitled') as latest_title from posts p where p.user_id = ",
                    span(0, 93),
                ),
                ("", span(94, 94)),
            ],
            vec![(number_expr("1", span(93, 94)), span(93, 94))],
        ),
        template(
            vec![
                ("select count(*) as total, max(p.title) as latest from posts p where p.user_id = ", span(0, 83)),
                ("", span(84, 84)),
            ],
            vec![(number_expr("1", span(83, 84)), span(83, 84))],
        ),
        template(
            vec![(
                "select jsonb_build_object('kind', 'post', 'nested', jsonb_build_object('flag', true)) as payload",
                span(0, 100),
            )],
            vec![],
        ),
        template(
            vec![(
                "select coalesce(jsonb_agg(jsonb_build_object('kind', 'post')), '[]'::jsonb) as payload from posts p where false",
                span(0, 116),
            )],
            vec![],
        ),
        template(
            vec![
                ("select array[u.role] as roles from users u where u.id = ", span(0, 58)),
                ("", span(59, 59)),
            ],
            vec![(number_expr("1", span(58, 59)), span(58, 59))],
        ),
    ]);

    assert_eq!(results[0].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[0].analysis.result_columns[0].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(results[0].analysis.cardinality, Some(QueryCardinality::One));

    assert_eq!(results[1].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[1].analysis.result_columns[0].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(results[1].analysis.result_columns[1].nullable, Some(true));
    assert_eq!(
        results[1].analysis.result_columns[1].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(results[1].analysis.cardinality, Some(QueryCardinality::One));

    assert_eq!(results[2].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[2].analysis.result_columns[0].ts_type.as_deref(),
        Some("{ kind: string; nested: { flag: boolean } }")
    );
    assert_eq!(results[2].analysis.cardinality, Some(QueryCardinality::One));

    assert_eq!(results[3].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[3].analysis.result_columns[0].ts_type.as_deref(),
        Some("{ kind: string }[]")
    );
    assert_eq!(results[3].analysis.cardinality, Some(QueryCardinality::One));

    assert_eq!(results[4].analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        results[4].analysis.result_columns[0].ts_type.as_deref(),
        Some("('admin' | 'member')[]")
    );
}

#[test]
fn refines_returning_type_emission_and_cardinality() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let mut results = analyze_templates(vec![template(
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
    )]);

    let result = results.pop().expect("one analysis result");
    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.analysis.result_columns[0].nullable, Some(false));
    assert_eq!(
        result.analysis.result_columns[0].ts_type.as_deref(),
        Some("string")
    );
    assert_eq!(result.analysis.result_columns[1].nullable, Some(false));
    assert_eq!(
        result.analysis.result_columns[1].ts_type.as_deref(),
        Some("'admin' | 'member'")
    );
    assert_eq!(result.analysis.cardinality, Some(QueryCardinality::One));
}
