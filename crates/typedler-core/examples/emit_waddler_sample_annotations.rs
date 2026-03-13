use std::env;
use std::time::Duration;

use tokio::runtime::Builder;
use tokio_postgres::NoTls;
use typedler_core::{
    analyze, render_row_type, AnalyzeRequest, ArrayExpr, CallArgument, CallExpr, DbMode,
    FrontendExpr, HostKind, IdentifierExpr, Interpolation, LiteralExpr, LiteralValue, MemberExpr,
    MemberProperty, QueryCandidate, QueryEntrypoint, RuntimeProfile, SourceFile, SourceLanguage,
    SourceSpan, StaticValue, TagEntrypoint, TemplateChunk, TemplateLiteral, TypeAnnotationSite,
    PROTOCOL_VERSION,
};

fn main() {
    ensure_default_env();

    if !ensure_pg_fixture() {
        eprintln!("PostgreSQL fixture setup failed. Check the local Docker database first.");
        std::process::exit(1);
    }

    let response = analyze(build_request()).expect("sample request should validate");

    let list_users = &response.results[0];
    let insert_seed = &response.results[1];

    assert!(
        list_users.diagnostics.is_empty(),
        "listUsersByRole should not degrade in the sample"
    );
    assert!(
        insert_seed.diagnostics.is_empty(),
        "insertSeedUsers should not degrade in the sample"
    );

    let list_users_type = render_row_type(&list_users.analysis.result_columns)
        .expect("listUsersByRole should render row type");
    let insert_seed_type = render_row_type(&insert_seed.analysis.result_columns)
        .expect("insertSeedUsers should render row type");

    println!("import {{ sql }} from \"./db.ts\";");
    println!();
    println!("export const seedUsers: Array<[string, string, \"admin\" | \"member\"]> = [");
    println!("  [\"alice@example.com\", \"Alice\", \"admin\"],");
    println!("  [\"bob@example.com\", \"Bob\", \"member\"],");
    println!("];");
    println!();
    println!("export function listUsersByRole(role: \"admin\" | \"member\") {{");
    println!("  return sql<{list_users_type}>`");
    println!("    select id, email, role");
    println!("    from oxlint_waddler_sample.users");
    println!("    where role = ${{role}}");
    println!("    order by id");
    println!("  `;");
    println!("}}");
    println!();
    println!("export function insertSeedUsers() {{");
    println!("  return sql<{insert_seed_type}>`");
    println!("    insert into oxlint_waddler_sample.users (email, name, role)");
    println!("    values ${{sql.values(seedUsers)}}");
    println!("    returning id, email, role");
    println!("  `;");
    println!("}}");
}

fn build_request() -> AnalyzeRequest {
    AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "examples/oxlint-waddler-sample/src/raw-queries.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:oxlint-waddler-sample".to_string()),
        },
        db_mode: DbMode::ShadowDb,
        candidates: vec![list_users_candidate(), insert_seed_candidate()],
    }
}

fn list_users_candidate() -> QueryCandidate {
    QueryCandidate {
        id: "candidate-list-users".to_string(),
        host: HostKind::Waddler,
        runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
        entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
            name: "sql".to_string(),
            span: span(0, 3),
            helper_receiver: None,
        }),
        annotation_site: Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: None,
            type_argument_text: None,
            existing_annotation: None,
        }),
        sql_span: span(0, 132),
        template: TemplateLiteral {
            quasis: vec![
                chunk(
                    "\n    select id, email, role\n    from oxlint_waddler_sample.users\n    where role = ",
                    span(0, 87),
                ),
                chunk("\n    order by id\n  ", span(88, 106)),
            ],
            interpolations: vec![Interpolation {
                index: 0,
                span: span(87, 88),
                expression: identifier("role", span(87, 88)),
                static_value: None,
            }],
        },
    }
}

fn insert_seed_candidate() -> QueryCandidate {
    let seed_matrix = FrontendExpr::Array(ArrayExpr {
        items: vec![
            row_array("alice@example.com", "Alice", "admin", span(0, 0)),
            row_array("bob@example.com", "Bob", "member", span(0, 0)),
        ],
        span: span(0, 0),
    });

    let values_call = FrontendExpr::Call(CallExpr {
        callee: Box::new(helper_member("values", span(0, 0))),
        arguments: vec![CallArgument {
            spread: false,
            span: span(0, 0),
            expression: seed_matrix,
        }],
        span: span(0, 0),
    });

    QueryCandidate {
        id: "candidate-insert-seed".to_string(),
        host: HostKind::Waddler,
        runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
        entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
            name: "sql".to_string(),
            span: span(0, 3),
            helper_receiver: None,
        }),
        annotation_site: Some(TypeAnnotationSite {
            tag_span: span(0, 3),
            type_argument_span: None,
            type_argument_text: None,
            existing_annotation: None,
        }),
        sql_span: span(0, 184),
        template: TemplateLiteral {
            quasis: vec![
                chunk(
                    "\n    insert into oxlint_waddler_sample.users (email, name, role)\n    values ",
                    span(0, 79),
                ),
                chunk("\n    returning id, email, role\n  ", span(80, 112)),
            ],
            interpolations: vec![Interpolation {
                index: 0,
                span: span(79, 80),
                expression: values_call,
                static_value: None,
            }],
        },
    }
}

fn row_array(email: &str, name: &str, role: &str, span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Array(ArrayExpr {
        items: vec![
            string_expr(email, span),
            string_expr(name, span),
            string_expr(role, span),
        ],
        span,
    })
}

fn helper_member(name: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Member(MemberExpr {
        object: Box::new(identifier("sql", source_span)),
        property: MemberProperty::Identifier {
            name: name.to_string(),
            span: source_span,
        },
        optional: false,
        span: source_span,
    })
}

fn identifier(name: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Identifier(IdentifierExpr {
        name: name.to_string(),
        span: source_span,
    })
}

fn string_expr(value: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Literal(LiteralExpr {
        value: StaticValue::Literal(LiteralValue::String(value.to_string())),
        span: source_span,
    })
}

fn chunk(text: &str, source_span: SourceSpan) -> TemplateChunk {
    TemplateChunk {
        cooked: text.to_string(),
        raw: text.to_string(),
        span: source_span,
    }
}

fn span(start: u32, end: u32) -> SourceSpan {
    SourceSpan::new(start, end)
}

fn ensure_default_env() {
    set_default_env("PGHOST", "127.0.0.1");
    set_default_env("PGPORT", "55432");
    set_default_env("PGUSER", "sql_lint");
    set_default_env("PGPASSWORD", "sql_lint");
    set_default_env("PGDATABASE", "sql_lint");
    set_default_env("SQL_ANALYZER_DB_TIMEOUT_MS", "1500");
    set_default_env(
        "SQL_ANALYZER_DB_SEARCH_PATH",
        "oxlint_waddler_sample,public",
    );
}

fn set_default_env(key: &str, value: &str) {
    if env::var_os(key).is_none() {
        env::set_var(key, value);
    }
}

fn ensure_pg_fixture() -> bool {
    let runtime = match Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(_) => return false,
    };

    runtime.block_on(async {
        let host = env::var("PGHOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = env::var("PGPORT")
            .ok()
            .and_then(|value| value.parse::<u16>().ok())
            .unwrap_or(55432);
        let user = env::var("PGUSER").unwrap_or_else(|_| "sql_lint".to_string());
        let password = env::var("PGPASSWORD").unwrap_or_else(|_| "sql_lint".to_string());
        let database = env::var("PGDATABASE").unwrap_or_else(|_| "sql_lint".to_string());

        let mut config = tokio_postgres::Config::new();
        config.host(host.as_str());
        config.port(port);
        config.user(user.as_str());
        config.password(password.as_str());
        config.dbname(database.as_str());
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
                create schema if not exists oxlint_waddler_sample;
                do $$
                begin
                  if not exists (
                    select 1
                    from pg_catalog.pg_type
                    join pg_catalog.pg_namespace
                      on pg_namespace.oid = pg_type.typnamespace
                    where pg_namespace.nspname = 'oxlint_waddler_sample'
                      and pg_type.typname = 'demo_role'
                  ) then
                    create type oxlint_waddler_sample.demo_role as enum ('admin', 'member');
                  end if;
                end
                $$;
                create table if not exists oxlint_waddler_sample.users (
                    id bigserial primary key,
                    email text not null unique,
                    name text not null,
                    role oxlint_waddler_sample.demo_role not null
                );
                "#,
            )
            .await
            .is_ok()
    })
}
