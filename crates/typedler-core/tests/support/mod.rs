use typedler_core::{
    AnalyzeRequest, ComparableTypeAnnotationNode, ComparableTypeAnnotationProperty,
    ExistingTypeAnnotation, FrontendExpr, HostKind, Interpolation, LiteralExpr, LiteralValue,
    NumberLiteral, QueryAnalysis, QueryCandidate, QueryEntrypoint, RuntimeProfile, SourceFile,
    SourceLanguage, SourceSpan, StaticValue, TagEntrypoint, TemplateChunk, TemplateLiteral,
    TypeAnnotationKeyword, TypeAnnotationModelVersion, TypeAnnotationSite,
    TypeAnnotationUnsupportedReason, PROTOCOL_VERSION,
};

pub fn span(start: u32, end: u32) -> SourceSpan {
    SourceSpan::new(start, end)
}

pub fn number_expr(raw: &str, source_span: SourceSpan) -> FrontendExpr {
    FrontendExpr::Literal(LiteralExpr {
        value: StaticValue::Literal(LiteralValue::Number(NumberLiteral {
            raw: raw.to_string(),
        })),
        span: source_span,
    })
}

pub fn template(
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

pub fn make_tag_candidate(
    id: impl Into<String>,
    template: TemplateLiteral,
    sql_span: SourceSpan,
    annotation_site: Option<TypeAnnotationSite>,
) -> QueryCandidate {
    QueryCandidate {
        id: id.into(),
        host: HostKind::Waddler,
        runtime_profile: RuntimeProfile::WaddlerNodePostgresDefault,
        entrypoint: QueryEntrypoint::Tag(TagEntrypoint {
            name: "sql".to_string(),
            span: span(0, 3),
            helper_receiver: None,
        }),
        annotation_site,
        sql_span,
        template,
    }
}

pub fn make_request(
    path: &str,
    db_mode: typedler_core::DbMode,
    candidates: Vec<QueryCandidate>,
) -> AnalyzeRequest {
    AnalyzeRequest {
        protocol_version: PROTOCOL_VERSION,
        file: SourceFile {
            path: path.to_string(),
            language: SourceLanguage::TypeScript,
            text_digest: Some(format!("sha256:{path}")),
        },
        db_mode,
        candidates,
    }
}

pub fn first_result(response: typedler_core::AnalyzeResponse) -> QueryAnalysis {
    response.results.into_iter().next().expect("one result")
}

pub fn comparable_annotation(
    properties: Vec<ComparableTypeAnnotationProperty>,
) -> ExistingTypeAnnotation {
    ExistingTypeAnnotation::Comparable {
        version: TypeAnnotationModelVersion::V1,
        properties,
    }
}

pub fn unsupported_annotation(reason: TypeAnnotationUnsupportedReason) -> ExistingTypeAnnotation {
    ExistingTypeAnnotation::Unsupported {
        version: TypeAnnotationModelVersion::V1,
        reason,
    }
}

pub fn comparable_property(
    name: &str,
    annotation: ComparableTypeAnnotationNode,
) -> ComparableTypeAnnotationProperty {
    ComparableTypeAnnotationProperty {
        name: name.to_string(),
        optional: false,
        annotation,
    }
}

pub fn keyword_annotation(keyword: TypeAnnotationKeyword) -> ComparableTypeAnnotationNode {
    ComparableTypeAnnotationNode::Keyword { keyword }
}
