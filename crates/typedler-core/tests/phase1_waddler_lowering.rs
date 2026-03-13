use typedler_core::{
    analyze, AnalysisStatus, AnalyzeRequest, ArrayExpr, CallArgument, CallExpr, DbMode,
    DiagnosticCategory, FrontendExpr, HostKind, IdentifierExpr, Interpolation, LiteralExpr,
    LiteralValue, LoweringStatus, MemberExpr, MemberProperty, NumberLiteral, ObjectExpr, ObjectKey,
    ObjectProperty, ParseStatus, QueryAnalysis, QueryCandidate, QueryEntrypoint, RuntimeProfile,
    SourceFile, SourceLanguage, SourceMapOrigin, SourceSpan, StaticValue, TagEntrypoint,
    TemplateChunk, TemplateLiteral, UnsupportedConstructKind, WrapperEntrypoint, PROTOCOL_VERSION,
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

fn array_expr(items: Vec<FrontendExpr>, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Array(ArrayExpr {
        items,
        span: source_span,
    })
}

fn object_expr(
    properties: Vec<(&str, FrontendExpr, SourceSpan)>,
    source_span: SourceSpan,
) -> FrontendExpr {
    FrontendExpr::Object(ObjectExpr {
        properties: properties
            .into_iter()
            .map(|(key, value, span)| ObjectProperty {
                key: ObjectKey::Identifier(key.to_string()),
                value,
                span,
            })
            .collect(),
        span: source_span,
    })
}

fn helper_member_on(receiver: &str, name: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Member(MemberExpr {
        object: Box::new(identifier_expr(receiver, source_span)),
        property: MemberProperty::Identifier {
            name: name.to_string(),
            span: source_span,
        },
        optional: false,
        span: source_span,
    })
}

fn helper_member(name: &str, source_span: SourceSpan) -> FrontendExpr {
    helper_member_on("sql", name, source_span)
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

fn helper_default(source_span: SourceSpan) -> FrontendExpr {
    helper_member("default", source_span)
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

fn analyze_tag_template(
    template: TemplateLiteral,
    tag_name: &str,
    helper_receiver: Option<&str>,
) -> QueryAnalysis {
    let request = AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "src/phase1.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:phase1".to_string()),
        },
        db_mode: DbMode::OfflineCatalog,
        candidates: vec![QueryCandidate {
            id: "candidate-1".to_string(),
            host: HostKind::Waddler,
            runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
            entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
                name: tag_name.to_string(),
                span: span(0, tag_name.len() as u32),
                helper_receiver: helper_receiver.map(ToOwned::to_owned),
            }),
            annotation_site: None,
            sql_span: span(0, 200),
            template,
        }],
    };

    let response = analyze(request).expect("phase1 request should validate");
    response.results.into_iter().next().expect("one result")
}

fn analyze_template(template: TemplateLiteral) -> QueryAnalysis {
    analyze_tag_template(template, "sql", None)
}

fn analyze_wrapper_template(template: TemplateLiteral, helper_receiver: &str) -> QueryAnalysis {
    let request = AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: "src/phase1-wrapper.ts".to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some("sha256:phase1-wrapper".to_string()),
        },
        db_mode: DbMode::OfflineCatalog,
        candidates: vec![QueryCandidate {
            id: "candidate-wrapper-1".to_string(),
            host: HostKind::Waddler,
            runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
            entrypoint: QueryEntrypoint::Wrapper(WrapperEntrypoint {
                name: "db.query".to_string(),
                span: span(0, 8),
                max_depth: 1,
                helper_receiver: Some(helper_receiver.to_string()),
            }),
            annotation_site: None,
            sql_span: span(0, 200),
            template,
        }],
    };

    let response = analyze(request).expect("phase1 wrapper request should validate");
    response.results.into_iter().next().expect("one result")
}

#[test]
fn lowers_regular_param_and_sql_default() {
    let result = analyze_template(template(
        vec![
            ("insert into users (name, created_at) values (", span(0, 44)),
            (", ", span(51, 53)),
            (")", span(66, 67)),
        ],
        vec![
            (string_expr("alice", span(44, 51)), span(44, 51)),
            (helper_default(span(53, 66)), span(53, 66)),
        ],
    ));

    assert_eq!(result.lowered.status, LoweringStatus::Lowered);
    assert_eq!(
        result.lowered.sql.as_deref(),
        Some("insert into users (name, created_at) values ($1, default)")
    );
    assert_eq!(result.lowered.positional_params.len(), 1);
    assert_eq!(result.lowered.positional_params[0].position, 1);
    assert_eq!(
        result.lowered.positional_params[0].value_hint,
        Some(StaticValue::Literal(LiteralValue::String(
            "alice".to_string()
        )))
    );
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::DbMetadataUnavailable
    );
    assert!(matches!(result.parse.status, ParseStatus::Parsed));
    assert!(matches!(
        result.analysis.status,
        AnalysisStatus::DbMetadataUnavailable
    ));
    assert!(result
        .lowered
        .source_map
        .iter()
        .any(|entry| entry.origin == SourceMapOrigin::DefaultToken));
}

#[test]
fn lowers_wrapper_candidates_using_recorded_helper_receiver() {
    let result = analyze_wrapper_template(
        template(
            vec![
                ("insert into users (name, created_at) values (", span(0, 44)),
                (", ", span(57, 59)),
                (")", span(75, 76)),
            ],
            vec![
                (string_expr("alice", span(44, 51)), span(44, 51)),
                (
                    helper_member_on("dbSql", "default", span(59, 75)),
                    span(59, 75),
                ),
            ],
        ),
        "dbSql",
    );

    assert_eq!(result.lowered.status, LoweringStatus::Lowered);
    assert_eq!(
        result.lowered.sql.as_deref(),
        Some("insert into users (name, created_at) values ($1, default)")
    );
    assert_eq!(result.lowered.positional_params.len(), 1);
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
fn lowers_member_tag_candidates_using_recorded_helper_receiver() {
    let result = analyze_tag_template(
        template(
            vec![
                ("insert into users (name, created_at) values (", span(0, 44)),
                (", ", span(57, 59)),
                (")", span(75, 76)),
            ],
            vec![
                (string_expr("alice", span(44, 51)), span(44, 51)),
                (
                    helper_member_on("sql", "default", span(59, 75)),
                    span(59, 75),
                ),
            ],
        ),
        "db.sql",
        Some("sql"),
    );

    assert_eq!(result.lowered.status, LoweringStatus::Lowered);
    assert_eq!(
        result.lowered.sql.as_deref(),
        Some("insert into users (name, created_at) values ($1, default)")
    );
    assert_eq!(result.lowered.positional_params.len(), 1);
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
fn lowers_sql_values_matrix_with_default_cells() {
    let values_expr = helper_call(
        "values",
        array_expr(
            vec![
                array_expr(
                    vec![
                        string_expr("Dan", span(40, 45)),
                        helper_default(span(47, 58)),
                    ],
                    span(39, 59),
                ),
                array_expr(
                    vec![
                        string_expr("Alex", span(62, 68)),
                        helper_default(span(70, 81)),
                    ],
                    span(61, 82),
                ),
            ],
            span(38, 83),
        ),
        span(28, 84),
    );

    let result = analyze_template(template(
        vec![
            ("insert into users (name, created_at) values ", span(0, 45)),
            ("", span(84, 84)),
        ],
        vec![(values_expr, span(45, 84))],
    ));

    assert_eq!(result.lowered.status, LoweringStatus::Lowered);
    assert_eq!(
        result.lowered.sql.as_deref(),
        Some("insert into users (name, created_at) values ($1, default), ($2, default)")
    );
    assert_eq!(result.lowered.positional_params.len(), 2);
    assert_eq!(result.lowered.positional_params[0].position, 1);
    assert_eq!(result.lowered.positional_params[1].position, 2);
    assert!(result
        .lowered
        .source_map
        .iter()
        .any(|entry| entry.origin == SourceMapOrigin::ValuesMatrix));
    assert!(result
        .lowered
        .ir
        .fragments
        .iter()
        .any(|fragment| matches!(fragment, typedler_core::SqlFragment::ValuesMatrix(_))));
}

#[test]
fn lowers_static_identifier_forms_using_waddler_semantics() {
    let columns = helper_call(
        "identifier",
        array_expr(
            vec![
                string_expr("id", span(9, 13)),
                string_expr("name", span(15, 21)),
            ],
            span(8, 22),
        ),
        span(0, 23),
    );
    let table = helper_call(
        "identifier",
        object_expr(
            vec![
                ("schema", string_expr("public", span(35, 43)), span(28, 43)),
                ("table", string_expr("users", span(53, 60)), span(46, 60)),
            ],
            span(27, 61),
        ),
        span(23, 62),
    );

    let result = analyze_template(template(
        vec![
            ("select ", span(0, 7)),
            (" from ", span(23, 29)),
            ("", span(62, 62)),
        ],
        vec![(columns, span(7, 23)), (table, span(29, 62))],
    ));

    assert_eq!(result.lowered.status, LoweringStatus::Lowered);
    assert_eq!(
        result.lowered.sql.as_deref(),
        Some("select \"id\", \"name\" from \"public\".\"users\"")
    );
    assert!(result.lowered.positional_params.is_empty());
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::DbMetadataUnavailable
    );
    assert!(result
        .lowered
        .source_map
        .iter()
        .any(|entry| entry.origin == SourceMapOrigin::IdentifierFragment));
}

#[test]
fn degrades_dynamic_identifier_with_explicit_diagnostic() {
    let dynamic_identifier = helper_call(
        "identifier",
        identifier_expr("schema_parts", span(22, 34)),
        span(7, 35),
    );

    let result = analyze_template(template(
        vec![("select * from ", span(0, 14)), ("", span(35, 35))],
        vec![(dynamic_identifier, span(14, 35))],
    ));

    assert_eq!(result.lowered.status, LoweringStatus::Degraded);
    assert!(result.lowered.sql.is_none());
    assert!(result.lowered.positional_params.is_empty());
    assert!(result.lowered.source_map.is_empty());
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::DynamicShapeNotEnumerable
    );
    assert!(matches!(result.parse.status, ParseStatus::NotRun));
    assert!(matches!(result.analysis.status, AnalysisStatus::NotRun));
    assert!(result.lowered.ir.fragments.iter().any(|fragment| {
        matches!(
            fragment,
            typedler_core::SqlFragment::UnsupportedHostConstruct(unsupported)
                if unsupported.kind == UnsupportedConstructKind::DynamicIdentifier
        )
    }));
}

#[test]
fn degrades_sql_raw_with_unsupported_helper_diagnostic() {
    let raw_expr = helper_call("raw", string_expr("id", span(15, 19)), span(7, 20));

    let result = analyze_template(template(
        vec![("select ", span(0, 7)), (" from users", span(20, 31))],
        vec![(raw_expr, span(7, 20))],
    ));

    assert_eq!(result.lowered.status, LoweringStatus::Degraded);
    assert!(result.lowered.sql.is_none());
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].category,
        DiagnosticCategory::UnsupportedHelperPattern
    );
    assert!(result.lowered.ir.fragments.iter().any(|fragment| {
        matches!(
            fragment,
            typedler_core::SqlFragment::UnsupportedHostConstruct(unsupported)
                if unsupported.kind == UnsupportedConstructKind::Raw
        )
    }));
}

#[test]
fn sql_values_accepts_dynamic_scalar_cells_when_shape_is_static() {
    let values_expr = helper_call(
        "values",
        array_expr(
            vec![array_expr(
                vec![
                    identifier_expr("name", span(31, 35)),
                    number_expr("20", span(37, 39)),
                ],
                span(30, 40),
            )],
            span(29, 41),
        ),
        span(18, 42),
    );

    let result = analyze_template(template(
        vec![
            ("insert into users values ", span(0, 25)),
            ("", span(42, 42)),
        ],
        vec![(values_expr, span(25, 42))],
    ));

    assert_eq!(result.lowered.status, LoweringStatus::Lowered);
    assert_eq!(
        result.lowered.sql.as_deref(),
        Some("insert into users values ($1, $2)")
    );
    assert_eq!(result.lowered.positional_params.len(), 2);
    assert_eq!(result.lowered.positional_params[0].value_hint, None);
    assert_eq!(
        result.lowered.positional_params[1].value_hint,
        Some(StaticValue::Literal(LiteralValue::Number(NumberLiteral {
            raw: "20".to_string()
        })))
    );
}
