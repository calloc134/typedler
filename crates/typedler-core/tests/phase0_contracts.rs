use std::{fs, path::PathBuf};

use typedler_core::{
    analyze, schema_documents, AnalyzeRequest, DbMode, DiagnosticCategory, FrontendExpr, HostKind,
    Interpolation, LiteralExpr, QueryAnalysis, QueryCandidate, QueryEntrypoint,
    RequestValidationError, RuntimeProfile, SourceFile, SourceLanguage, SourceSpan, StaticValue,
    TagEntrypoint, TemplateChunk, TemplateLiteral, PROTOCOL_VERSION,
};

fn sample_request() -> AnalyzeRequest {
    AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "src/example.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:phase0".to_string()),
        },
        db_mode: DbMode::ShadowDb,
        candidates: vec![QueryCandidate {
            id: "candidate-1".to_string(),
            host: HostKind::Waddler,
            runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
            entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
                name: "sql".to_string(),
                span: SourceSpan::new(0, 3),
                helper_receiver: None,
            }),
            annotation_site: None,
            sql_span: SourceSpan::new(0, 31),
            template: TemplateLiteral {
                quasis: vec![
                    TemplateChunk {
                        cooked: "select * from users where id = ".to_string(),
                        raw: "select * from users where id = ".to_string(),
                        span: SourceSpan::new(0, 31),
                    },
                    TemplateChunk {
                        cooked: String::new(),
                        raw: String::new(),
                        span: SourceSpan::new(36, 36),
                    },
                ],
                interpolations: vec![Interpolation {
                    index: 0,
                    span: SourceSpan::new(31, 36),
                    expression: FrontendExpr::Literal(LiteralExpr {
                        value: StaticValue::Literal(typedler_core::LiteralValue::Number(
                            typedler_core::NumberLiteral {
                                raw: "42".to_string(),
                            },
                        )),
                        span: SourceSpan::new(31, 36),
                    }),
                    static_value: Some(StaticValue::Literal(typedler_core::LiteralValue::Number(
                        typedler_core::NumberLiteral {
                            raw: "42".to_string(),
                        },
                    ))),
                }],
            },
        }],
    }
}

#[test]
fn pending_query_analysis_returns_phase0_shape() {
    let request = sample_request();
    let result = QueryAnalysis::pending(&request.candidates[0], request.db_mode);

    assert_eq!(result.candidate_id, "candidate-1");
    assert!(result.lowered.sql.is_none());
    assert!(result.lowered.ir.fragments.is_empty());
    assert!(result.diagnostics.is_empty());
    assert!(matches!(
        result.parse.status,
        typedler_core::ParseStatus::NotRun
    ));
    assert!(matches!(
        result.analysis.status,
        typedler_core::AnalysisStatus::NotRun
    ));
}

#[test]
fn request_validation_rejects_invalid_template_arity() {
    let mut request = sample_request();
    request.candidates[0].template.quasis.pop();

    let error = analyze(request).expect_err("invalid arity must be rejected");

    assert_eq!(
        error,
        RequestValidationError::InvalidTemplateArity {
            candidate_id: "candidate-1".to_string(),
            quasis: 1,
            interpolations: 1,
        }
    );
}

#[test]
fn diagnostic_categories_serialize_in_snake_case() {
    let encoded =
        serde_json::to_string(&DiagnosticCategory::AnalysisPrecisionDegraded).expect("serialize");
    assert_eq!(encoded, "\"analysis_precision_degraded\"");
}

#[test]
fn schema_snapshots_are_current() {
    let schema_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas");

    for document in schema_documents() {
        let path = schema_dir.join(document.file_name);
        let expected = fs::read_to_string(&path).unwrap_or_else(|_| {
            panic!(
                "missing schema snapshot at {}. regenerate with `cargo run -p typedler-core --example generate_schemas`",
                path.display()
            )
        });

        assert_eq!(
            expected, document.contents,
            "schema snapshot drifted for {}. regenerate with `cargo run -p typedler-core --example generate_schemas`",
            document.file_name
        );
    }
}
