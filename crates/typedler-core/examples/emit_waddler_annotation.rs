use std::env;
use std::time::Duration;

use tokio::runtime::Builder;
use tokio_postgres::NoTls;
use typedler_core::{
    analyze, render_row_type, AnalyzeRequest, DbMode, FrontendExpr, HostKind, Interpolation,
    LiteralExpr, LiteralValue, NumberLiteral, QueryCandidate, QueryEntrypoint, RuntimeProfile,
    SourceFile, SourceLanguage, SourceSpan, StaticValue, TagEntrypoint, TemplateChunk,
    TemplateLiteral, TypeAnnotationSite, PROTOCOL_VERSION,
};

fn main() {
    ensure_default_env();

    if !ensure_pg_fixture() {
        eprintln!("PostgreSQL fixture setup failed. Check the Phase 5 Docker database first.");
        std::process::exit(1);
    }

    let request = AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "examples/waddler-typegen/input.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:waddler-typegen-example".to_string()),
        },
        db_mode: DbMode::ShadowDb,
        candidates: vec![QueryCandidate {
            id: "candidate-0".to_string(),
            host: HostKind::Waddler,
            runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
            entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
                name: "sql".to_string(),
                span: SourceSpan::new(0, 3),
                helper_receiver: None,
            }),
            annotation_site: Some(TypeAnnotationSite {
                tag_span: SourceSpan::new(0, 3),
                type_argument_span: None,
                type_argument_text: None,
                existing_annotation: None,
            }),
            sql_span: SourceSpan::new(0, 256),
            template: TemplateLiteral {
                quasis: vec![
                    TemplateChunk {
                        cooked: "select u.id,\n       coalesce(p.title, 'untitled') as latest_title,\n       array[u.role] as roles\nfrom users u\nleft join posts p on p.user_id = u.id\nwhere u.id = ".to_string(),
                        raw: "select u.id,\n       coalesce(p.title, 'untitled') as latest_title,\n       array[u.role] as roles\nfrom users u\nleft join posts p on p.user_id = u.id\nwhere u.id = ".to_string(),
                        span: SourceSpan::new(0, 170),
                    },
                    TemplateChunk {
                        cooked: String::new(),
                        raw: String::new(),
                        span: SourceSpan::new(171, 171),
                    },
                ],
                interpolations: vec![Interpolation {
                    index: 0,
                    span: SourceSpan::new(170, 171),
                    expression: FrontendExpr::Literal(LiteralExpr {
                        value: StaticValue::Literal(LiteralValue::Number(NumberLiteral {
                            raw: "1".to_string(),
                        })),
                        span: SourceSpan::new(170, 171),
                    }),
                    static_value: Some(StaticValue::Literal(LiteralValue::Number(NumberLiteral {
                        raw: "1".to_string(),
                    }))),
                }],
            },
        }],
    };

    let response = analyze(request).expect("example request should validate");
    let result = &response.results[0];
    let row_type = render_row_type(result.analysis.result_columns.as_slice())
        .expect("supported example should render row type");

    println!("Suggested annotation:\n");
    println!("sql<{row_type}>`");
    println!("select u.id,");
    println!("       coalesce(p.title, 'untitled') as latest_title,");
    println!("       array[u.role] as roles");
    println!("from users u");
    println!("left join posts p on p.user_id = u.id");
    println!("where u.id = $1");
    println!("`");
}

fn ensure_default_env() {
    set_default_env("PGHOST", "127.0.0.1");
    set_default_env("PGPORT", "55432");
    set_default_env("PGUSER", "sql_lint");
    set_default_env("PGPASSWORD", "sql_lint");
    set_default_env("PGDATABASE", "sql_lint");
    set_default_env("SQL_ANALYZER_DB_TIMEOUT_MS", "1500");
    set_default_env("SQL_ANALYZER_DB_SEARCH_PATH", "phase3_fixture,public");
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
}
