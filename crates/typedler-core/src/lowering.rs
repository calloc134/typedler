use crate::db_analysis::DbAnalysisSession;
use crate::parse::analyze_lowered_query;
use crate::semantic::refine_analysis;
use crate::{
    has_unique_column_names, render_row_type, validate_type_annotation,
    validate_type_annotation_text, AnalysisStatus, CallExpr, Diagnostic, DiagnosticCategory,
    DiagnosticSuggestion, FrontendExpr, HostKind, IdentifierFragment, IdentifierPart,
    Interpolation, LiteralValue, LoweredQuery, LoweringStatus, MemberProperty, ParseStatus,
    PositionalParam, QueryAnalysis, QueryCandidate, QueryEntrypoint, SourceMapEntry,
    SourceMapOrigin, SourceSpan, SqlFragment, SqlIr, StaticObjectField, StaticValue, TextFragment,
    TextRange, TypeAnnotationValidation, UnsupportedConstructKind, UnsupportedHostConstruct,
    ValueParam, ValuesCell, ValuesMatrix, ValuesRow,
};

#[derive(Debug)]
pub(crate) struct LoweringResult {
    pub lowered: LoweredQuery,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
struct FragmentEmission {
    fragment: SqlFragment,
    origin: SourceMapOrigin,
    source_span: SourceSpan,
    rendered_sql: Option<String>,
}

impl FragmentEmission {
    fn rendered(
        fragment: SqlFragment,
        origin: SourceMapOrigin,
        source_span: SourceSpan,
        rendered_sql: impl Into<String>,
    ) -> Self {
        Self {
            fragment,
            origin,
            source_span,
            rendered_sql: Some(rendered_sql.into()),
        }
    }

    fn unrendered(fragment: SqlFragment, origin: SourceMapOrigin, source_span: SourceSpan) -> Self {
        Self {
            fragment,
            origin,
            source_span,
            rendered_sql: None,
        }
    }
}

#[derive(Debug)]
enum LoweredInterpolation {
    Supported {
        emissions: Vec<FragmentEmission>,
        positional_params: Vec<PositionalParam>,
    },
    Unsupported(Box<UnsupportedLowering>),
}

#[derive(Debug)]
struct ValuesCellLowering {
    cell: ValuesCell,
    sql: String,
    positional_param: Option<PositionalParam>,
}

#[derive(Debug)]
struct UnsupportedLowering {
    emission: FragmentEmission,
    diagnostic: Diagnostic,
}

pub(crate) fn analyze_candidate(
    candidate: &QueryCandidate,
    db_session: &mut DbAnalysisSession,
) -> QueryAnalysis {
    let lowering = lower_candidate(candidate);
    let parse = analyze_lowered_query(&lowering.lowered, candidate.sql_span);
    let mut analysis = db_session.analyze_query(
        &lowering.lowered,
        &parse.result,
        candidate.sql_span,
        candidate.runtime_profile,
    );
    refine_analysis(&lowering.lowered, &parse.result, &mut analysis.result);
    let mut diagnostics = lowering.diagnostics;
    diagnostics.extend(parse.diagnostics);
    diagnostics.extend(analysis.diagnostics);

    let mut query_analysis = QueryAnalysis {
        candidate_id: candidate.id.clone(),
        host: candidate.host,
        entrypoint: candidate.entrypoint.clone(),
        lowered: lowering.lowered,
        parse: parse.result,
        analysis: analysis.result,
        diagnostics,
    };

    append_type_annotation_diagnostic(candidate, &mut query_analysis);

    query_analysis
}

fn append_type_annotation_diagnostic(
    candidate: &QueryCandidate,
    query_analysis: &mut QueryAnalysis,
) {
    if candidate.host != HostKind::Waddler {
        return;
    }

    let Some(annotation_site) = &candidate.annotation_site else {
        return;
    };

    if !matches!(query_analysis.lowered.status, LoweringStatus::Lowered) {
        return;
    }

    if !matches!(query_analysis.parse.status, ParseStatus::Parsed) {
        return;
    }

    if !matches!(query_analysis.analysis.status, AnalysisStatus::Succeeded) {
        return;
    }

    if !query_analysis.diagnostics.is_empty() {
        return;
    }

    if query_analysis.analysis.result_columns.is_empty() {
        return;
    }

    if !has_unique_column_names(&query_analysis.analysis.result_columns) {
        let mut diagnostic = Diagnostic::new(
            DiagnosticCategory::AnalysisPrecisionDegraded,
            "inferred row type cannot be rendered because the query output has duplicate column names",
            annotation_site.tag_span,
        );
        diagnostic.notes.push(
            "Phase 6 only suggests annotations for result sets with stable unique property names."
                .to_string(),
        );
        query_analysis.diagnostics.push(diagnostic);
        return;
    }

    let Some(expected_row_type) = render_row_type(&query_analysis.analysis.result_columns) else {
        return;
    };
    let replacement = format!("<{expected_row_type}>");

    match annotation_site.type_argument_span {
        None => {
            let mut diagnostic = Diagnostic::new(
                DiagnosticCategory::MissingTypeAnnotation,
                "supported Waddler query is missing a validated row type annotation",
                annotation_site.tag_span,
            );
            push_expected_actual_notes(
                &mut diagnostic,
                &expected_row_type,
                "no row type annotation",
            );
            diagnostic.suggestion = Some(DiagnosticSuggestion {
                message: "Insert inferred row type annotation".to_string(),
                replacement,
                span: SourceSpan::new(annotation_site.tag_span.end, annotation_site.tag_span.end),
            });
            query_analysis.diagnostics.push(diagnostic);
        }
        Some(type_argument_span) => {
            let validation = match (
                annotation_site.existing_annotation.as_ref(),
                annotation_site.type_argument_text.as_deref(),
            ) {
                (Some(existing_annotation), _) => {
                    validate_type_annotation(&query_analysis.analysis.result_columns, existing_annotation)
                }
                (None, Some(type_argument_text)) => validate_type_annotation_text(
                    &query_analysis.analysis.result_columns,
                    type_argument_text,
                ),
                (None, None) => Some(TypeAnnotationValidation::Invalid {
                    reason: "structured type annotation payload and raw type argument text were not present in the bridge request"
                        .to_string(),
                }),
            };

            match validation {
                Some(TypeAnnotationValidation::Matches) => {}
                Some(TypeAnnotationValidation::Mismatch { expected, actual }) => {
                    let mut diagnostic = Diagnostic::new(
                        DiagnosticCategory::IncorrectTypeAnnotation,
                        "supported Waddler query has an incorrect row type annotation",
                        type_argument_span,
                    );
                    push_expected_actual_notes(&mut diagnostic, &expected, &actual);
                    diagnostic.suggestion = Some(DiagnosticSuggestion {
                        message: "Replace with inferred row type annotation".to_string(),
                        replacement,
                        span: type_argument_span,
                    });
                    query_analysis.diagnostics.push(diagnostic);
                }
                Some(TypeAnnotationValidation::Invalid { reason }) => {
                    let mut diagnostic = Diagnostic::new(
                        DiagnosticCategory::InvalidTypeAnnotation,
                        "supported Waddler query has a type annotation that cannot be validated soundly",
                        type_argument_span,
                    );
                    diagnostic.notes.push(reason);
                    diagnostic.suggestion = Some(DiagnosticSuggestion {
                        message: "Replace with inferred row type annotation".to_string(),
                        replacement,
                        span: type_argument_span,
                    });
                    query_analysis.diagnostics.push(diagnostic);
                }
                None => {}
            }
        }
    }
}

fn push_expected_actual_notes(diagnostic: &mut Diagnostic, expected: &str, actual: &str) {
    diagnostic.notes.push(format!("expected: {expected}"));
    diagnostic.notes.push(format!("actual: {actual}"));
}

pub(crate) fn lower_candidate(candidate: &QueryCandidate) -> LoweringResult {
    match candidate.host {
        HostKind::Waddler => lower_waddler_candidate(candidate),
        HostKind::PostgresJs => unsupported_host(candidate),
    }
}

fn unsupported_host(candidate: &QueryCandidate) -> LoweringResult {
    let source_span = candidate.sql_span;
    let detail = "postgres_js lowering is not implemented in phase 1".to_string();
    let unsupported = UnsupportedHostConstruct {
        host: candidate.host,
        kind: UnsupportedConstructKind::UnknownHelper,
        source_span,
        detail: Some(detail.clone()),
    };

    let mut diagnostic = Diagnostic::new(
        DiagnosticCategory::UnsupportedHelperPattern,
        "postgres.js lowering is out of scope for Phase 1",
        source_span,
    );
    diagnostic
        .notes
        .push("Phase 1 only implements Waddler lowering.".to_string());

    LoweringResult {
        lowered: LoweredQuery {
            status: LoweringStatus::Degraded,
            sql: None,
            positional_params: Vec::new(),
            source_map: Vec::new(),
            ir: SqlIr {
                fragments: vec![SqlFragment::UnsupportedHostConstruct(unsupported)],
            },
        },
        diagnostics: vec![diagnostic],
    }
}

fn lower_waddler_candidate(candidate: &QueryCandidate) -> LoweringResult {
    let helper_receiver = helper_receiver_name(candidate).to_string();
    let mut builder = WaddlerLoweringBuilder::new(candidate, helper_receiver);
    builder.lower();
    builder.finish()
}

struct WaddlerLoweringBuilder<'a> {
    candidate: &'a QueryCandidate,
    helper_receiver: String,
    fragments: Vec<SqlFragment>,
    positional_params: Vec<PositionalParam>,
    source_map: Vec<SourceMapEntry>,
    diagnostics: Vec<Diagnostic>,
    rendered_sql: String,
    next_position: u32,
    degraded: bool,
}

impl<'a> WaddlerLoweringBuilder<'a> {
    fn new(candidate: &'a QueryCandidate, helper_receiver: String) -> Self {
        Self {
            candidate,
            helper_receiver,
            fragments: Vec::new(),
            positional_params: Vec::new(),
            source_map: Vec::new(),
            diagnostics: Vec::new(),
            rendered_sql: String::new(),
            next_position: 1,
            degraded: false,
        }
    }

    fn lower(&mut self) {
        for (index, quasi) in self.candidate.template.quasis.iter().enumerate() {
            self.push_template_chunk(quasi.cooked.as_str(), quasi.span);

            if let Some(interpolation) = self.candidate.template.interpolations.get(index) {
                self.push_interpolation(interpolation);
            }
        }
    }

    fn finish(self) -> LoweringResult {
        let status = if self.degraded {
            LoweringStatus::Degraded
        } else {
            LoweringStatus::Lowered
        };

        LoweringResult {
            lowered: LoweredQuery {
                status,
                sql: (!self.degraded).then_some(self.rendered_sql),
                positional_params: if self.degraded {
                    Vec::new()
                } else {
                    self.positional_params
                },
                source_map: if self.degraded {
                    Vec::new()
                } else {
                    self.source_map
                },
                ir: SqlIr {
                    fragments: self.fragments,
                },
            },
            diagnostics: self.diagnostics,
        }
    }

    fn push_template_chunk(&mut self, text: &str, source_span: SourceSpan) {
        if text.is_empty() {
            return;
        }

        let fragment = SqlFragment::Text(TextFragment {
            text: text.to_string(),
            source_span,
        });

        self.push_emission(FragmentEmission::rendered(
            fragment,
            SourceMapOrigin::Text,
            source_span,
            text,
        ));
    }

    fn push_interpolation(&mut self, interpolation: &Interpolation) {
        match lower_waddler_interpolation(
            interpolation,
            self.candidate.host,
            self.helper_receiver.as_str(),
            &mut self.next_position,
        ) {
            LoweredInterpolation::Supported {
                emissions,
                positional_params,
            } => {
                for emission in emissions {
                    self.push_emission(emission);
                }
                self.positional_params.extend(positional_params);
            }
            LoweredInterpolation::Unsupported(unsupported) => {
                let UnsupportedLowering {
                    emission,
                    diagnostic,
                } = *unsupported;
                self.degraded = true;
                self.push_emission(emission);
                self.diagnostics.push(diagnostic);
            }
        }
    }

    fn push_emission(&mut self, emission: FragmentEmission) {
        let fragment_index = self.fragments.len() as u32;
        self.fragments.push(emission.fragment);

        if let Some(rendered_sql) = emission.rendered_sql {
            let start = self.rendered_sql.len() as u32;
            self.rendered_sql.push_str(rendered_sql.as_str());
            let end = self.rendered_sql.len() as u32;
            self.source_map.push(SourceMapEntry {
                fragment_index,
                lowered_range: TextRange::new(start, end),
                source_span: emission.source_span,
                origin: emission.origin,
            });
        }
    }
}

fn helper_receiver_name(candidate: &QueryCandidate) -> &str {
    match &candidate.entrypoint {
        QueryEntrypoint::Tag(tag) => tag.helper_receiver.as_deref().unwrap_or(tag.name.as_str()),
        QueryEntrypoint::Wrapper(wrapper) => wrapper.helper_receiver.as_deref().unwrap_or("sql"),
    }
}

fn lower_waddler_interpolation(
    interpolation: &Interpolation,
    host: HostKind,
    helper_receiver: &str,
    next_position: &mut u32,
) -> LoweredInterpolation {
    if let Some(helper) = match_waddler_helper(&interpolation.expression, helper_receiver) {
        return match helper {
            WaddlerHelper::Default => lower_default(interpolation.span),
            WaddlerHelper::Values(call) => {
                lower_values(call, interpolation.span, host, helper_receiver, next_position)
            }
            WaddlerHelper::Identifier(call) => lower_identifier(call, interpolation.span, host),
            WaddlerHelper::Unsupported { kind, detail } => unsupported_helper(
                host,
                interpolation.span,
                kind,
                detail,
                vec![
                    "Phase 1 supports only sql.values(...), sql.default, and statically enumerable sql.identifier(...)."
                        .to_string(),
                ],
            ),
        };
    }

    lower_value_param(
        interpolation.span,
        interpolation
            .static_value
            .clone()
            .or_else(|| static_value_from_expr(&interpolation.expression)),
        next_position,
    )
}

fn lower_default(source_span: SourceSpan) -> LoweredInterpolation {
    LoweredInterpolation::Supported {
        emissions: vec![FragmentEmission::rendered(
            SqlFragment::DefaultToken(crate::DefaultToken { source_span }),
            SourceMapOrigin::DefaultToken,
            source_span,
            "default",
        )],
        positional_params: Vec::new(),
    }
}

fn lower_value_param(
    source_span: SourceSpan,
    value_hint: Option<StaticValue>,
    next_position: &mut u32,
) -> LoweredInterpolation {
    let position = *next_position;
    *next_position += 1;

    let fragment = SqlFragment::ValueParam(ValueParam {
        position,
        source_span,
        value_hint: value_hint.clone(),
    });
    let positional_param = PositionalParam {
        position,
        source_span,
        value_hint,
    };

    LoweredInterpolation::Supported {
        emissions: vec![FragmentEmission::rendered(
            fragment,
            SourceMapOrigin::ValueParam,
            source_span,
            format!("${position}"),
        )],
        positional_params: vec![positional_param],
    }
}

fn lower_values(
    call: &CallExpr,
    source_span: SourceSpan,
    host: HostKind,
    helper_receiver: &str,
    next_position: &mut u32,
) -> LoweredInterpolation {
    let Some(argument) = single_non_spread_argument(call) else {
        return unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.values(...) requires exactly one non-spread argument".to_string(),
            vec![
                "Pass a statically enumerable array of row arrays to sql.values(...).".to_string(),
            ],
        );
    };

    let rows_expr = match &argument.expression {
        FrontendExpr::Array(rows_expr) => rows_expr,
        expr if is_dynamic_expression(expr) => {
            return dynamic_shape(
                host,
                source_span,
                UnsupportedConstructKind::DynamicValuesShape,
                "sql.values(...) requires a statically enumerable row matrix".to_string(),
            );
        }
        _ => {
            return unsupported_helper(
                host,
                source_span,
                UnsupportedConstructKind::UnknownHelper,
                "sql.values(...) requires an array literal of row arrays".to_string(),
                vec!["Example: sql.values([[name, age], [otherName, otherAge]])".to_string()],
            );
        }
    };

    if rows_expr.items.is_empty() {
        return unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.values(...) requires at least one row".to_string(),
            vec!["Waddler does not accept an empty row matrix.".to_string()],
        );
    }

    let mut rows = Vec::with_capacity(rows_expr.items.len());
    let mut row_sql = Vec::with_capacity(rows_expr.items.len());
    let mut positional_params = Vec::new();

    for row_expr in &rows_expr.items {
        let row_array = match row_expr {
            FrontendExpr::Array(row_array) => row_array,
            expr if is_dynamic_expression(expr) => {
                return dynamic_shape(
                    host,
                    expr_span(expr),
                    UnsupportedConstructKind::DynamicValuesShape,
                    "sql.values(...) rows must be statically enumerable arrays".to_string(),
                );
            }
            _ => {
                return unsupported_helper(
                    host,
                    expr_span(row_expr),
                    UnsupportedConstructKind::UnknownHelper,
                    "sql.values(...) rows must be array literals".to_string(),
                    vec!["Each row should look like [value1, value2, ...].".to_string()],
                );
            }
        };

        if row_array.items.is_empty() {
            return unsupported_helper(
                host,
                row_array.span,
                UnsupportedConstructKind::UnknownHelper,
                "sql.values(...) rows cannot be empty".to_string(),
                vec!["Waddler requires each row passed to sql.values(...) to contain at least one cell.".to_string()],
            );
        }

        let mut cells = Vec::with_capacity(row_array.items.len());
        let mut rendered_cells = Vec::with_capacity(row_array.items.len());

        for cell_expr in &row_array.items {
            match lower_values_cell(cell_expr, host, helper_receiver, next_position) {
                Ok(lowered_cell) => {
                    if let Some(positional_param) = lowered_cell.positional_param {
                        positional_params.push(positional_param);
                    }
                    rendered_cells.push(lowered_cell.sql);
                    cells.push(lowered_cell.cell);
                }
                Err(unsupported) => return unsupported,
            }
        }

        rows.push(ValuesRow {
            cells,
            source_span: row_array.span,
        });
        row_sql.push(format!("({})", rendered_cells.join(", ")));
    }

    LoweredInterpolation::Supported {
        emissions: vec![FragmentEmission::rendered(
            SqlFragment::ValuesMatrix(ValuesMatrix { rows, source_span }),
            SourceMapOrigin::ValuesMatrix,
            source_span,
            row_sql.join(", "),
        )],
        positional_params,
    }
}

fn lower_values_cell(
    expr: &FrontendExpr,
    host: HostKind,
    helper_receiver: &str,
    next_position: &mut u32,
) -> Result<ValuesCellLowering, LoweredInterpolation> {
    if let Some(helper) = match_waddler_helper(expr, helper_receiver) {
        return match helper {
            WaddlerHelper::Default => Ok(ValuesCellLowering {
                cell: ValuesCell::DefaultToken(crate::DefaultToken {
                    source_span: expr_span(expr),
                }),
                sql: "default".to_string(),
                positional_param: None,
            }),
            WaddlerHelper::Values(_) => Err(unsupported_helper(
                host,
                expr_span(expr),
                UnsupportedConstructKind::NestedFragment,
                "nested sql.values(...) is not supported".to_string(),
                vec![
                    "Keep sql.values(...) as the top-level interpolation for the VALUES clause."
                        .to_string(),
                ],
            )),
            WaddlerHelper::Identifier(_) => Err(unsupported_helper(
                host,
                expr_span(expr),
                UnsupportedConstructKind::UnknownHelper,
                "sql.identifier(...) is not supported inside sql.values(...)".to_string(),
                vec!["Use plain values or sql.default inside sql.values(...).".to_string()],
            )),
            WaddlerHelper::Unsupported { kind, detail } => Err(unsupported_helper(
                host,
                expr_span(expr),
                kind,
                detail,
                vec![
                    "Only sql.default is supported as a nested helper inside sql.values(...)."
                        .to_string(),
                ],
            )),
        };
    }

    let position = *next_position;
    *next_position += 1;

    let value_hint = static_value_from_expr(expr);
    let source_span = expr_span(expr);

    Ok(ValuesCellLowering {
        cell: ValuesCell::ValueParam(ValueParam {
            position,
            source_span,
            value_hint: value_hint.clone(),
        }),
        sql: format!("${position}"),
        positional_param: Some(PositionalParam {
            position,
            source_span,
            value_hint,
        }),
    })
}

fn lower_identifier(
    call: &CallExpr,
    source_span: SourceSpan,
    host: HostKind,
) -> LoweredInterpolation {
    let Some(argument) = single_non_spread_argument(call) else {
        return unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.identifier(...) requires exactly one non-spread argument".to_string(),
            vec!["Pass a string, an identifier object, or an array of those forms.".to_string()],
        );
    };

    match lower_identifier_argument(&argument.expression, source_span, host) {
        Ok(emissions) => LoweredInterpolation::Supported {
            emissions,
            positional_params: Vec::new(),
        },
        Err(unsupported) => unsupported,
    }
}

fn lower_identifier_argument(
    expr: &FrontendExpr,
    source_span: SourceSpan,
    host: HostKind,
) -> Result<Vec<FragmentEmission>, LoweredInterpolation> {
    match expr {
        FrontendExpr::Literal(literal) => match &literal.value {
            StaticValue::Literal(LiteralValue::String(value)) => Ok(vec![identifier_emission(
                vec![IdentifierPart {
                    text: value.clone(),
                    span: literal.span,
                }],
                None,
                source_span,
            )]),
            _ => Err(unsupported_helper(
                host,
                literal.span,
                UnsupportedConstructKind::UnknownHelper,
                "sql.identifier(...) string form requires a string literal".to_string(),
                vec![
                    "Use a string literal, an identifier object, or an array of those forms."
                        .to_string(),
                ],
            )),
        },
        FrontendExpr::Object(object) => lower_identifier_object(object, source_span, host)
            .map(|(parts, alias)| vec![identifier_emission(parts, alias, source_span)]),
        FrontendExpr::Array(array) => lower_identifier_array(array, source_span, host),
        expr if is_dynamic_expression(expr) => Err(dynamic_shape(
            host,
            expr_span(expr),
            UnsupportedConstructKind::DynamicIdentifier,
            "sql.identifier(...) requires a statically enumerable identifier shape".to_string(),
        )),
        _ => Err(unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.identifier(...) only supports strings, identifier objects, and arrays of them"
                .to_string(),
            vec!["Example: sql.identifier({ schema: \"public\", table: \"users\" })".to_string()],
        )),
    }
}

fn lower_identifier_array(
    array: &crate::ArrayExpr,
    source_span: SourceSpan,
    host: HostKind,
) -> Result<Vec<FragmentEmission>, LoweredInterpolation> {
    if array.items.is_empty() {
        return Err(unsupported_helper(
            host,
            array.span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.identifier(...) does not accept an empty array".to_string(),
            vec!["Provide at least one identifier entry.".to_string()],
        ));
    }

    let mut emissions = Vec::new();

    for (index, item) in array.items.iter().enumerate() {
        if index > 0 {
            emissions.push(FragmentEmission::rendered(
                SqlFragment::Text(TextFragment {
                    text: ", ".to_string(),
                    source_span,
                }),
                SourceMapOrigin::Text,
                source_span,
                ", ",
            ));
        }

        match item {
            FrontendExpr::Literal(literal) => match &literal.value {
                StaticValue::Literal(LiteralValue::String(value)) => {
                    emissions.push(identifier_emission(
                        vec![IdentifierPart {
                            text: value.clone(),
                            span: literal.span,
                        }],
                        None,
                        source_span,
                    ));
                }
                _ => {
                    return Err(unsupported_helper(
                        host,
                        literal.span,
                        UnsupportedConstructKind::UnknownHelper,
                        "sql.identifier(...) arrays only support string literals and identifier objects"
                            .to_string(),
                        vec!["Waddler treats string arrays as comma-separated identifier lists.".to_string()],
                    ));
                }
            },
            FrontendExpr::Object(object) => {
                let (parts, alias) = lower_identifier_object(object, source_span, host)?;
                emissions.push(identifier_emission(parts, alias, source_span));
            }
            FrontendExpr::Array(nested_array) => {
                return Err(unsupported_helper(
                    host,
                    nested_array.span,
                    UnsupportedConstructKind::UnknownHelper,
                    "sql.identifier(...) does not accept arrays of arrays".to_string(),
                    vec!["Use a flat array of strings or identifier objects.".to_string()],
                ));
            }
            expr if is_dynamic_expression(expr) => {
                return Err(dynamic_shape(
                    host,
                    expr_span(expr),
                    UnsupportedConstructKind::DynamicIdentifier,
                    "sql.identifier(...) array entries must be statically enumerable".to_string(),
                ));
            }
            _ => {
                return Err(unsupported_helper(
                    host,
                    expr_span(item),
                    UnsupportedConstructKind::UnknownHelper,
                    "sql.identifier(...) arrays only support string literals and identifier objects"
                        .to_string(),
                    vec!["Waddler treats string arrays as comma-separated identifier lists.".to_string()],
                ));
            }
        }
    }

    Ok(emissions)
}

fn lower_identifier_object(
    object: &crate::ObjectExpr,
    source_span: SourceSpan,
    host: HostKind,
) -> Result<(Vec<IdentifierPart>, Option<String>), LoweredInterpolation> {
    let mut schema = None;
    let mut table = None;
    let mut column = None;
    let mut alias = None;

    for property in &object.properties {
        let key = match &property.key {
            crate::ObjectKey::Identifier(key) | crate::ObjectKey::String(key) => key.as_str(),
        };

        match key {
            "schema" => match static_identifier_property(&property.value) {
                Ok(value) => {
                    schema = Some(IdentifierPart {
                        text: value,
                        span: property.span,
                    })
                }
                Err(unsupported) => return Err(remap_unsupported_span(unsupported, property.span)),
            },
            "table" => match static_identifier_property(&property.value) {
                Ok(value) => {
                    table = Some(IdentifierPart {
                        text: value,
                        span: property.span,
                    })
                }
                Err(unsupported) => return Err(remap_unsupported_span(unsupported, property.span)),
            },
            "column" => match static_identifier_property(&property.value) {
                Ok(value) => {
                    column = Some(IdentifierPart {
                        text: value,
                        span: property.span,
                    })
                }
                Err(unsupported) => return Err(remap_unsupported_span(unsupported, property.span)),
            },
            "as" => match static_identifier_property(&property.value) {
                Ok(value) => alias = Some(value),
                Err(unsupported) => return Err(remap_unsupported_span(unsupported, property.span)),
            },
            other => {
                return Err(unsupported_helper(
                    host,
                    property.span,
                    UnsupportedConstructKind::UnknownHelper,
                    format!("sql.identifier(...) object property `{other}` is not supported"),
                    vec!["Supported keys are schema, table, column, and as.".to_string()],
                ));
            }
        }
    }

    if schema.is_none() && table.is_none() && column.is_none() && alias.is_none() {
        return Err(unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.identifier(...) object must specify at least one supported property".to_string(),
            vec!["Supported keys are schema, table, column, and as.".to_string()],
        ));
    }

    if schema.is_some() && table.is_none() && column.is_some() {
        return Err(unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.identifier(...) cannot specify schema and column without table".to_string(),
            vec!["Use { schema, table, column } when qualifying a column.".to_string()],
        ));
    }

    if alias.is_some() && table.is_none() && column.is_none() {
        let message = if schema.is_none() {
            "sql.identifier(...) cannot specify only `as`".to_string()
        } else {
            "sql.identifier(...) requires `table` or `column` when `as` is present".to_string()
        };

        return Err(unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            message,
            vec!["Use `as` with a table or column identifier.".to_string()],
        ));
    }

    let mut parts = Vec::new();
    if let Some(schema) = schema {
        parts.push(schema);
    }
    if let Some(table) = table {
        parts.push(table);
    }
    if let Some(column) = column {
        parts.push(column);
    }

    if parts.is_empty() {
        return Err(unsupported_helper(
            host,
            source_span,
            UnsupportedConstructKind::UnknownHelper,
            "sql.identifier(...) object must specify schema, table, or column".to_string(),
            vec!["`as` alone is not enough to produce an identifier fragment.".to_string()],
        ));
    }

    Ok((parts, alias))
}

fn static_identifier_property(expr: &FrontendExpr) -> Result<String, LoweredInterpolation> {
    match expr {
        FrontendExpr::Literal(literal) => match &literal.value {
            StaticValue::Literal(LiteralValue::String(value)) => Ok(value.clone()),
            _ => Err(unsupported_value_shape(expr_span(expr))),
        },
        expr if is_dynamic_expression(expr) => Err(dynamic_identifier_property(expr_span(expr))),
        _ => Err(unsupported_value_shape(expr_span(expr))),
    }
}

fn unsupported_value_shape(source_span: SourceSpan) -> LoweredInterpolation {
    unsupported_helper(
        HostKind::Waddler,
        source_span,
        UnsupportedConstructKind::UnknownHelper,
        "sql.identifier(...) object properties must be string literals".to_string(),
        vec![
            "Use string literals or let the extractor fold shallow const values before analysis."
                .to_string(),
        ],
    )
}

fn dynamic_identifier_property(source_span: SourceSpan) -> LoweredInterpolation {
    dynamic_shape(
        HostKind::Waddler,
        source_span,
        UnsupportedConstructKind::DynamicIdentifier,
        "sql.identifier(...) object properties must be statically enumerable".to_string(),
    )
}

fn remap_unsupported_span(
    lowering: LoweredInterpolation,
    source_span: SourceSpan,
) -> LoweredInterpolation {
    match lowering {
        LoweredInterpolation::Supported { .. } => lowering,
        LoweredInterpolation::Unsupported(unsupported) => {
            let UnsupportedLowering {
                mut emission,
                mut diagnostic,
            } = *unsupported;
            diagnostic.primary_span = source_span;
            emission.source_span = source_span;

            if let SqlFragment::UnsupportedHostConstruct(unsupported) = &mut emission.fragment {
                unsupported.source_span = source_span;
            }

            LoweredInterpolation::Unsupported(Box::new(UnsupportedLowering {
                emission,
                diagnostic,
            }))
        }
    }
}

fn identifier_emission(
    parts: Vec<IdentifierPart>,
    alias: Option<String>,
    source_span: SourceSpan,
) -> FragmentEmission {
    let sql = render_identifier(parts.as_slice(), alias.as_deref());

    FragmentEmission::rendered(
        SqlFragment::IdentifierFragment(IdentifierFragment {
            parts,
            source_span,
            alias,
        }),
        SourceMapOrigin::IdentifierFragment,
        source_span,
        sql,
    )
}

fn render_identifier(parts: &[IdentifierPart], alias: Option<&str>) -> String {
    let mut rendered = parts
        .iter()
        .map(|part| quote_identifier(part.text.as_str()))
        .collect::<Vec<_>>()
        .join(".");

    if let Some(alias) = alias {
        rendered.push_str(" as ");
        rendered.push_str(quote_identifier(alias).as_str());
    }

    rendered
}

fn quote_identifier(value: &str) -> String {
    format!("\"{value}\"")
}

fn single_non_spread_argument(call: &CallExpr) -> Option<&crate::CallArgument> {
    match call.arguments.as_slice() {
        [argument] if !argument.spread => Some(argument),
        _ => None,
    }
}

fn static_value_from_expr(expr: &FrontendExpr) -> Option<StaticValue> {
    match expr {
        FrontendExpr::Literal(literal) => Some(literal.value.clone()),
        FrontendExpr::Array(array) => array
            .items
            .iter()
            .map(static_value_from_expr)
            .collect::<Option<Vec<_>>>()
            .map(StaticValue::Array),
        FrontendExpr::Object(object) => object
            .properties
            .iter()
            .map(|property| {
                let key = match &property.key {
                    crate::ObjectKey::Identifier(key) | crate::ObjectKey::String(key) => {
                        key.clone()
                    }
                };

                static_value_from_expr(&property.value)
                    .map(|value| StaticObjectField { key, value })
            })
            .collect::<Option<Vec<_>>>()
            .map(StaticValue::Object),
        _ => None,
    }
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

fn is_dynamic_expression(expr: &FrontendExpr) -> bool {
    matches!(
        expr,
        FrontendExpr::Identifier(_)
            | FrontendExpr::Member(_)
            | FrontendExpr::Call(_)
            | FrontendExpr::Unknown(_)
    )
}

enum WaddlerHelper<'a> {
    Default,
    Values(&'a CallExpr),
    Identifier(&'a CallExpr),
    Unsupported {
        kind: UnsupportedConstructKind,
        detail: String,
    },
}

fn match_waddler_helper<'a>(
    expr: &'a FrontendExpr,
    helper_receiver: &str,
) -> Option<WaddlerHelper<'a>> {
    match expr {
        FrontendExpr::Member(member) if member_targets_helper(member, helper_receiver) => {
            match &member.property {
                MemberProperty::Identifier { name, .. } if name == "default" => {
                    Some(WaddlerHelper::Default)
                }
                MemberProperty::Identifier { name, .. } => Some(WaddlerHelper::Unsupported {
                    kind: UnsupportedConstructKind::UnknownHelper,
                    detail: format!(
                        "helper member `{}.{name}` is not supported",
                        helper_receiver
                    ),
                }),
                MemberProperty::Computed { .. } => Some(WaddlerHelper::Unsupported {
                    kind: UnsupportedConstructKind::UnknownHelper,
                    detail: "computed helper member access is not supported".to_string(),
                }),
            }
        }
        FrontendExpr::Call(call) => match helper_call_name(call, helper_receiver) {
            Some("values") => Some(WaddlerHelper::Values(call)),
            Some("identifier") => Some(WaddlerHelper::Identifier(call)),
            Some("raw") => Some(WaddlerHelper::Unsupported {
                kind: UnsupportedConstructKind::Raw,
                detail: "sql.raw(...) is outside the Phase 1 lowering subset".to_string(),
            }),
            Some("unsafe") => Some(WaddlerHelper::Unsupported {
                kind: UnsupportedConstructKind::Unsafe,
                detail: "sql.unsafe(...) is outside the Phase 1 lowering subset".to_string(),
            }),
            Some(name) => Some(WaddlerHelper::Unsupported {
                kind: UnsupportedConstructKind::UnknownHelper,
                detail: format!("helper `{}.{name}(...)` is not supported", helper_receiver),
            }),
            None => None,
        },
        _ => None,
    }
}

fn member_targets_helper(member: &crate::MemberExpr, helper_receiver: &str) -> bool {
    match member.object.as_ref() {
        FrontendExpr::Identifier(identifier) => identifier.name == helper_receiver,
        _ => false,
    }
}

fn helper_call_name<'a>(call: &'a CallExpr, helper_receiver: &str) -> Option<&'a str> {
    let FrontendExpr::Member(member) = call.callee.as_ref() else {
        return None;
    };

    if !member_targets_helper(member, helper_receiver) {
        return None;
    }

    match &member.property {
        MemberProperty::Identifier { name, .. } => Some(name.as_str()),
        MemberProperty::Computed { .. } => Some("<computed>"),
    }
}

fn unsupported_helper(
    host: HostKind,
    source_span: SourceSpan,
    kind: UnsupportedConstructKind,
    detail: String,
    notes: Vec<String>,
) -> LoweredInterpolation {
    let unsupported = UnsupportedHostConstruct {
        host,
        kind,
        source_span,
        detail: Some(detail.clone()),
    };

    let mut diagnostic = Diagnostic::new(
        DiagnosticCategory::UnsupportedHelperPattern,
        detail,
        source_span,
    );
    diagnostic.notes = notes;

    LoweredInterpolation::Unsupported(Box::new(UnsupportedLowering {
        emission: FragmentEmission::unrendered(
            SqlFragment::UnsupportedHostConstruct(unsupported),
            SourceMapOrigin::UnsupportedHostConstruct,
            source_span,
        ),
        diagnostic,
    }))
}

fn dynamic_shape(
    host: HostKind,
    source_span: SourceSpan,
    kind: UnsupportedConstructKind,
    message: String,
) -> LoweredInterpolation {
    let unsupported = UnsupportedHostConstruct {
        host,
        kind,
        source_span,
        detail: Some(message.clone()),
    };

    let mut diagnostic = Diagnostic::new(
        DiagnosticCategory::DynamicShapeNotEnumerable,
        message,
        source_span,
    );
    diagnostic.notes.push(
        "Lowering needs literal/object/array structure to be materialized by extraction or shallow const folding."
            .to_string(),
    );

    LoweredInterpolation::Unsupported(Box::new(UnsupportedLowering {
        emission: FragmentEmission::unrendered(
            SqlFragment::UnsupportedHostConstruct(unsupported),
            SourceMapOrigin::UnsupportedHostConstruct,
            source_span,
        ),
        diagnostic,
    }))
}
