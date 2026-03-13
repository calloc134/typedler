mod support;

use std::env;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tokio::runtime::Builder;
use tokio_postgres::NoTls;
use typedler_core::{
    analyze, AnalysisStatus, ComparableTypeAnnotationNode, ComparableTypeAnnotationProperty,
    DbMode, DiagnosticCategory, DiagnosticSeverity, ParseStatus, TypeAnnotationKeyword,
    TypeAnnotationSite, TypeAnnotationUnsupportedReason,
};

use support::{
    comparable_annotation, comparable_property, first_result, keyword_annotation, make_request,
    make_tag_candidate, number_expr, span, template, unsupported_annotation,
};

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
fn emits_missing_type_annotation_error_with_insertion_fix_for_supported_waddler_tag() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let candidate = make_tag_candidate(
        "candidate-1",
        template(
            vec![
                ("select id, email, role from users where id = ", span(4, 48)),
                ("", span(49, 49)),
            ],
            vec![(number_expr("1", span(48, 49)), span(48, 49))],
        ),
        span(0, 49),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: None,
            type_argument_text: None,
            existing_annotation: None,
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6.ts",
            DbMode::ShadowDb,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(result.parse.status, ParseStatus::Parsed));
    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0];
    assert_eq!(
        diagnostic.category,
        DiagnosticCategory::MissingTypeAnnotation
    );
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Error);
    assert_eq!(
        diagnostic.notes,
        vec![
            "expected: {\n  id: string;\n  email: string;\n  role: 'admin' | 'member';\n}"
                .to_string(),
            "actual: no row type annotation".to_string(),
        ]
    );
    let suggestion = diagnostic
        .suggestion
        .as_ref()
        .expect("phase6 diagnostic should carry suggestion");
    assert_eq!(suggestion.span, span(3, 3));
    assert_eq!(
        suggestion.replacement,
        "<{\n  id: string;\n  email: string;\n  role: 'admin' | 'member';\n}>"
    );
}

#[test]
fn does_not_emit_annotation_diagnostic_when_existing_inline_annotation_matches() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let candidate = make_tag_candidate(
        "candidate-1",
        template(
            vec![
                ("select id, email from users where id = ", span(16, 55)),
                ("", span(56, 56)),
            ],
            vec![(number_expr("1", span(55, 56)), span(55, 56))],
        ),
        span(0, 56),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: Some(span(3, 36)),
            type_argument_text: Some("<{ email: string; id: string }>".to_string()),
            existing_annotation: Some(comparable_annotation(vec![
                comparable_property("email", keyword_annotation(TypeAnnotationKeyword::String)),
                comparable_property("id", keyword_annotation(TypeAnnotationKeyword::String)),
            ])),
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6-typed.ts",
            DbMode::ShadowDb,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert!(result.diagnostics.is_empty());
}

#[test]
fn emits_incorrect_type_annotation_replacement_when_existing_inline_annotation_mismatches() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let candidate = make_tag_candidate(
        "candidate-1",
        template(
            vec![
                ("select id, email from users where id = ", span(32, 71)),
                ("", span(72, 72)),
            ],
            vec![(number_expr("1", span(71, 72)), span(71, 72))],
        ),
        span(0, 72),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: Some(span(3, 32)),
            type_argument_text: Some("<{ id: number; email: string }>".to_string()),
            existing_annotation: Some(comparable_annotation(vec![
                comparable_property("id", keyword_annotation(TypeAnnotationKeyword::Number)),
                comparable_property("email", keyword_annotation(TypeAnnotationKeyword::String)),
            ])),
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6-incorrect-type.ts",
            DbMode::ShadowDb,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0];
    assert_eq!(
        diagnostic.category,
        DiagnosticCategory::IncorrectTypeAnnotation
    );
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Error);
    assert_eq!(diagnostic.primary_span, span(3, 32));
    assert_eq!(
        diagnostic.notes,
        vec![
            "expected: {\n  id: string;\n  email: string;\n}".to_string(),
            "actual: { id: number; email: string }".to_string(),
        ]
    );
    let suggestion = diagnostic
        .suggestion
        .as_ref()
        .expect("incorrect annotation diagnostic should carry a replacement");
    assert_eq!(suggestion.span, span(3, 32));
    assert_eq!(
        suggestion.replacement,
        "<{\n  id: string;\n  email: string;\n}>"
    );
}

#[test]
fn emits_invalid_type_annotation_diagnostic_for_uncomparable_existing_annotation() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let candidate = make_tag_candidate(
        "candidate-1",
        template(
            vec![
                ("select id from users where id = ", span(12, 43)),
                ("", span(44, 44)),
            ],
            vec![(number_expr("1", span(43, 44)), span(43, 44))],
        ),
        span(0, 44),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: Some(span(3, 12)),
            type_argument_text: Some("<UserRow>".to_string()),
            existing_annotation: Some(unsupported_annotation(
                TypeAnnotationUnsupportedReason::NamedReference,
            )),
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6-invalid-type.ts",
            DbMode::ShadowDb,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0];
    assert_eq!(
        diagnostic.category,
        DiagnosticCategory::InvalidTypeAnnotation
    );
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Error);
    assert_eq!(diagnostic.primary_span, span(3, 12));
    assert_eq!(
        diagnostic.notes,
        vec![
            "type annotation contains named references that cannot be validated soundly in the current phase"
                .to_string()
        ]
    );
    let suggestion = diagnostic
        .suggestion
        .as_ref()
        .expect("invalid annotation diagnostic should still carry a replacement");
    assert_eq!(suggestion.span, span(3, 12));
    assert_eq!(suggestion.replacement, "<{\n  id: string;\n}>");
}

#[test]
fn matches_nested_comparable_annotation_from_bridge_payload() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let candidate = make_tag_candidate(
        "candidate-1",
        template(
            vec![(
                "select jsonb_build_object('kind', 'post', 'nested', jsonb_build_object('flag', true)) as payload",
                span(51, 145),
            )],
            vec![],
        ),
        span(0, 145),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: Some(span(3, 51)),
            type_argument_text: Some(
                "<{ payload: { nested: { flag: boolean }; kind: string } } >".to_string(),
            ),
            existing_annotation: Some(comparable_annotation(vec![ComparableTypeAnnotationProperty {
                name: "payload".to_string(),
                optional: false,
                annotation: ComparableTypeAnnotationNode::Object {
                    properties: vec![
                        ComparableTypeAnnotationProperty {
                            name: "nested".to_string(),
                            optional: false,
                            annotation: ComparableTypeAnnotationNode::Object {
                                properties: vec![ComparableTypeAnnotationProperty {
                                    name: "flag".to_string(),
                                    optional: false,
                                    annotation: keyword_annotation(TypeAnnotationKeyword::Boolean),
                                }],
                            },
                        },
                        ComparableTypeAnnotationProperty {
                            name: "kind".to_string(),
                            optional: false,
                            annotation: keyword_annotation(TypeAnnotationKeyword::String),
                        },
                    ],
                },
            }])),
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6-nested-type.ts",
            DbMode::ShadowDb,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert!(result.diagnostics.is_empty());
}

#[test]
fn does_not_emit_suggestion_for_invalid_sql() {
    let candidate = make_tag_candidate(
        "candidate-1",
        template(vec![("select id from users where", span(4, 30))], vec![]),
        span(0, 30),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: None,
            type_argument_text: None,
            existing_annotation: None,
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6-invalid.ts",
            DbMode::OfflineCatalog,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(
        result.parse.status,
        ParseStatus::UnsupportedSqlSyntax
    ));
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::UnsupportedSqlSyntax
    );
    assert!(result.diagnostics[0].suggestion.is_none());
}

#[test]
fn emits_no_fix_diagnostic_for_duplicate_output_names() {
    let _env_guard = env_lock();

    if !ensure_pg_fixture() {
        return;
    }

    let candidate = make_tag_candidate(
        "candidate-1",
        template(vec![("select 1 as id, 2 as id", span(4, 26))], vec![]),
        span(0, 26),
        Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: None,
            type_argument_text: None,
            existing_annotation: None,
        }),
    );

    let result = first_result(
        analyze(make_request(
            "src/phase6-duplicate-columns.ts",
            DbMode::ShadowDb,
            vec![candidate],
        ))
        .expect("phase6 request should validate"),
    );

    assert!(matches!(result.analysis.status, AnalysisStatus::Succeeded));
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::AnalysisPrecisionDegraded
    );
    assert!(result.diagnostics[0].suggestion.is_none());
}
