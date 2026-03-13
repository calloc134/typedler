use typedler_core::{
    analyze, AnalysisStatus, AnalyzeRequest, CallArgument, CallExpr, DbMode, DiagnosticCategory,
    FrontendExpr, HostKind, IdentifierExpr, Interpolation, LiteralExpr, LiteralValue, MemberExpr,
    MemberProperty, NumberLiteral, ParseStatus, QueryAnalysis, QueryCandidate, QueryEntrypoint,
    RuntimeProfile, SourceFile, SourceLanguage, SourceSpan, StaticValue, TagEntrypoint,
    TemplateChunk, TemplateLiteral, PROTOCOL_VERSION,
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

fn identifier_expr(name: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Identifier(IdentifierExpr {
        name: name.to_string(),
        span: source_span,
    })
}

fn helper_member(name: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Member(MemberExpr {
        object: Box::new(identifier_expr("sql", source_span)),
        property: MemberProperty::Identifier {
            name: name.to_string(),
            span: source_span,
        },
        optional: false,
        span: source_span,
    })
}

fn helper_call(name: &str, argument: FrontendExpr, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Call(CallExpr {
        callee: Box::new(helper_member(name, source_span)),
        arguments: vec![CallArgument {
            spread: false,
            span: expr_span(&argument),
            expression: argument,
        }],
        span: source_span,
    })
}

fn expr_span(expr: &FrontendExpr) -> SourceSpan {
    match expr {
        FrontendExpr::Literal(literal) => literal.span,
        FrontendExpr::Array(array) => array.span,
        FrontendExpr::Object(object) => object.span,
        FrontendExpr::Identifier(identifier) => identifier.span,
        FrontendExpr::Member(member) => member.span,
        FrontendExpr::Call(call) => call.span,
        FrontendExpr::Unknown(unknown) => unknown.span,
    }
}

fn static_value(expr: &FrontendExpr) -> Option<StaticValue> {
    match expr {
        FrontendExpr::Literal(literal) => Some(literal.value.clone()),
        _ => None,
    }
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
                static_value: static_value(&expression),
                expression,
                span: source_span,
            })
            .collect(),
    }
}

fn analyze_template(template: TemplateLiteral) -> QueryAnalysis {
    let request = AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "src/phase2.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:phase2".to_string()),
        },
        db_mode: DbMode::OfflineCatalog,
        candidates: vec![QueryCandidate {
            id: "candidate-1".to_string(),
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
        }],
    };

    let response = analyze(request).expect("phase2 request should validate");
    response.results.into_iter().next().expect("one result")
}

#[test]
fn parses_lowered_sql_and_populates_normalized_sql_and_fingerprint() {
    let result = analyze_template(template(
        vec![
            ("select * from users where id = ", span(0, 31)),
            ("", span(33, 33)),
        ],
        vec![(number_expr("42", span(31, 33)), span(31, 33))],
    ));

    assert!(matches!(result.parse.status, ParseStatus::Parsed));
    assert_eq!(
        result.parse.normalized_sql.as_deref(),
        Some("select * from users where id = $1")
    );
    assert_eq!(
        result.parse.fingerprint.as_deref(),
        Some(
            pg_query::fingerprint("select * from users where id = $1")
                .expect("fingerprint should succeed")
                .hex
                .as_str()
        )
    );
    assert!(result.parse.detail.is_none());
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::DbMetadataUnavailable
    );
    assert!(matches!(
        result.analysis.status,
        AnalysisStatus::DbMetadataUnavailable
    ));
}

#[test]
fn keeps_parse_not_run_when_lowering_is_degraded() {
    let result = analyze_template(template(
        vec![("select * from users ", span(0, 20)), ("", span(38, 38))],
        vec![(
            helper_call(
                "raw",
                string_expr("where id = 1", span(28, 38)),
                span(20, 38),
            ),
            span(20, 38),
        )],
    ));

    assert!(matches!(result.parse.status, ParseStatus::NotRun));
    assert_eq!(result.parse.normalized_sql, None);
    assert_eq!(result.parse.fingerprint, None);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::UnsupportedHelperPattern
    );
}

#[test]
fn classifies_plain_parse_failures_as_unsupported_sql_syntax() {
    let result = analyze_template(template(
        vec![("select * from users where", span(0, 25))],
        vec![],
    ));

    assert!(matches!(
        result.parse.status,
        ParseStatus::UnsupportedSqlSyntax
    ));
    assert_eq!(result.parse.normalized_sql, None);
    assert_eq!(result.parse.fingerprint, None);
    assert!(result
        .parse
        .detail
        .as_deref()
        .is_some_and(|detail| detail.contains("parse failed")));
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::UnsupportedSqlSyntax
    );
}

#[test]
fn classifies_pg18_returning_alias_syntax_as_parser_version_mismatch() {
    let result = analyze_template(template(
        vec![(
            "update users set name = 'alice' returning with (old as o, new as n) o.name, n.name",
            span(0, 88),
        )],
        vec![],
    ));

    assert!(matches!(
        result.parse.status,
        ParseStatus::ParserVersionMismatch
    ));
    assert_eq!(result.parse.normalized_sql, None);
    assert_eq!(result.parse.fingerprint, None);
    assert!(result
        .parse
        .detail
        .as_deref()
        .is_some_and(|detail| detail.contains("parse failed")));
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::ParserVersionMismatch
    );
}
