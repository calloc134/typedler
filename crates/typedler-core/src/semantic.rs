use std::collections::HashSet;

use pg_query::protobuf::{self, node::Node as PgNode};

use crate::{
    DbAnalysisResult, LoweredQuery, ParseResult, ParseStatus, QueryCardinality,
    ResultColumnMetadata,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ColumnConstraint {
    qualifier: Option<String>,
    column: String,
}

#[derive(Debug, Default)]
struct QueryContext {
    nullable_labels: HashSet<String>,
    non_null_constraints: HashSet<ColumnConstraint>,
}

#[derive(Debug, Default)]
struct ExprInference {
    nullable: Option<bool>,
    ts_type: Option<String>,
}

pub(crate) fn refine_analysis(
    lowered: &LoweredQuery,
    parse: &ParseResult,
    analysis: &mut DbAnalysisResult,
) {
    if !matches!(parse.status, ParseStatus::Parsed) {
        return;
    }

    let Some(sql) = lowered.sql.as_deref() else {
        return;
    };

    let Ok(parsed) = pg_query::parse(sql) else {
        return;
    };
    let Some(node) = parsed
        .protobuf
        .stmts
        .first()
        .and_then(|stmt| stmt.stmt.as_ref())
        .and_then(|stmt| stmt.node.as_ref())
    else {
        return;
    };

    match node {
        PgNode::SelectStmt(select) => refine_select(select, analysis),
        PgNode::InsertStmt(insert) => refine_insert(insert, analysis),
        PgNode::UpdateStmt(update) => refine_update(update, analysis),
        PgNode::DeleteStmt(delete) => refine_delete(delete, analysis),
        _ => {}
    }
}

fn refine_select(select: &protobuf::SelectStmt, analysis: &mut DbAnalysisResult) {
    let context = QueryContext {
        nullable_labels: collect_nullable_labels_from_from_clause(&select.from_clause),
        non_null_constraints: collect_non_null_constraints(select.where_clause.as_deref()),
    };

    apply_target_refinements(&select.target_list, analysis, &context);
    analysis.cardinality = Some(infer_select_cardinality(select));
}

fn refine_insert(insert: &protobuf::InsertStmt, analysis: &mut DbAnalysisResult) {
    apply_target_refinements(&insert.returning_list, analysis, &QueryContext::default());

    if !insert.returning_list.is_empty() {
        analysis.cardinality = Some(infer_insert_cardinality(insert));
    }
}

fn refine_update(update: &protobuf::UpdateStmt, analysis: &mut DbAnalysisResult) {
    let context = QueryContext {
        nullable_labels: collect_nullable_labels_from_from_clause(&update.from_clause),
        non_null_constraints: collect_non_null_constraints(update.where_clause.as_deref()),
    };

    apply_target_refinements(&update.returning_list, analysis, &context);

    if !update.returning_list.is_empty() {
        analysis.cardinality = Some(QueryCardinality::ReturningMany);
    }
}

fn refine_delete(delete: &protobuf::DeleteStmt, analysis: &mut DbAnalysisResult) {
    let context = QueryContext {
        nullable_labels: collect_nullable_labels_from_from_clause(&delete.using_clause),
        non_null_constraints: collect_non_null_constraints(delete.where_clause.as_deref()),
    };

    apply_target_refinements(&delete.returning_list, analysis, &context);

    if !delete.returning_list.is_empty() {
        analysis.cardinality = Some(QueryCardinality::ReturningMany);
    }
}

fn apply_target_refinements(
    targets: &[protobuf::Node],
    analysis: &mut DbAnalysisResult,
    context: &QueryContext,
) {
    if targets.len() != analysis.result_columns.len() {
        return;
    }

    for (target, column) in targets.iter().zip(analysis.result_columns.iter_mut()) {
        let Some(PgNode::ResTarget(target)) = target.node.as_ref() else {
            return;
        };
        let Some(expression) = target.val.as_deref() else {
            continue;
        };

        let inference = infer_top_level_expression(expression, column, context);

        if let Some(nullable) = inference.nullable {
            column.nullable = Some(nullable);
        }
        if let Some(ts_type) = inference.ts_type {
            column.ts_type = Some(ts_type);
        }
    }
}

fn infer_top_level_expression(
    expression: &protobuf::Node,
    column: &ResultColumnMetadata,
    context: &QueryContext,
) -> ExprInference {
    if let Some(PgNode::ColumnRef(column_ref)) = expression.node.as_ref() {
        return ExprInference {
            nullable: direct_column_nullable(column_ref, column, context),
            ts_type: None,
        };
    }

    let mut inference = infer_expression(expression, context);

    if inference
        .ts_type
        .as_deref()
        .map(is_unknown_ts_type)
        .unwrap_or(true)
    {
        inference.ts_type = column.ts_type.clone().or(inference.ts_type);
    }
    if inference.nullable.is_none() {
        inference.nullable = column.nullable;
    }

    inference
}

fn is_unknown_ts_type(ts_type: &str) -> bool {
    matches!(ts_type, "unknown" | "unknown[]" | "Record<string, unknown>")
}

fn infer_expression(expression: &protobuf::Node, context: &QueryContext) -> ExprInference {
    match expression.node.as_ref() {
        Some(PgNode::AConst(constant)) => infer_constant(constant),
        Some(PgNode::AArrayExpr(array)) => infer_array_literal(array, context),
        Some(PgNode::ArrayExpr(array)) => infer_array_expression(array, context),
        Some(PgNode::CoalesceExpr(expr)) => infer_coalesce(expr, context),
        Some(PgNode::FuncCall(call)) => infer_function_call(call, context),
        Some(PgNode::TypeCast(cast)) => infer_type_cast(cast, context),
        Some(PgNode::ColumnRef(_)) => ExprInference::default(),
        _ => ExprInference::default(),
    }
}

fn infer_constant(constant: &protobuf::AConst) -> ExprInference {
    if constant.isnull {
        return ExprInference {
            nullable: Some(true),
            ts_type: Some("null".to_string()),
        };
    }

    let ts_type = match constant.val.as_ref() {
        Some(protobuf::a_const::Val::Boolval(_)) => "boolean",
        Some(protobuf::a_const::Val::Ival(_)) | Some(protobuf::a_const::Val::Fval(_)) => "number",
        Some(protobuf::a_const::Val::Sval(_)) | Some(protobuf::a_const::Val::Bsval(_)) => "string",
        None => "unknown",
    };

    ExprInference {
        nullable: Some(false),
        ts_type: Some(ts_type.to_string()),
    }
}

fn infer_array_expression(array: &protobuf::ArrayExpr, context: &QueryContext) -> ExprInference {
    let element_types = array
        .elements
        .iter()
        .filter_map(|element| infer_expression(element, context).ts_type)
        .collect::<Vec<_>>();

    let ts_type = if element_types.is_empty() {
        "unknown[]".to_string()
    } else if element_types.iter().all(|ty| ty == &element_types[0]) {
        format!("{}[]", array_element_ts_type(&element_types[0]))
    } else {
        "unknown[]".to_string()
    };

    ExprInference {
        nullable: Some(false),
        ts_type: Some(ts_type),
    }
}

fn infer_array_literal(array: &protobuf::AArrayExpr, context: &QueryContext) -> ExprInference {
    let element_types = array
        .elements
        .iter()
        .filter_map(|element| infer_expression(element, context).ts_type)
        .collect::<Vec<_>>();

    let ts_type = if element_types.is_empty() {
        "unknown[]".to_string()
    } else if element_types.iter().all(|ty| ty == &element_types[0]) {
        format!("{}[]", array_element_ts_type(&element_types[0]))
    } else {
        "unknown[]".to_string()
    };

    ExprInference {
        nullable: Some(false),
        ts_type: Some(ts_type),
    }
}

fn infer_coalesce(expression: &protobuf::CoalesceExpr, context: &QueryContext) -> ExprInference {
    let args = expression
        .args
        .iter()
        .map(|arg| infer_expression(arg, context))
        .collect::<Vec<_>>();

    let nullable = if args.iter().any(|arg| arg.nullable == Some(false)) {
        Some(false)
    } else if args.is_empty() {
        None
    } else {
        Some(true)
    };

    let ts_type = args
        .iter()
        .find_map(|arg| match arg.ts_type.as_deref() {
            Some("null") | None => None,
            Some(ts_type) => Some(ts_type.to_string()),
        })
        .or_else(|| args.iter().find_map(|arg| arg.ts_type.clone()));

    ExprInference { nullable, ts_type }
}

fn infer_function_call(call: &protobuf::FuncCall, context: &QueryContext) -> ExprInference {
    let name = function_name(call);

    match name.as_str() {
        "count" => ExprInference {
            nullable: Some(false),
            ts_type: None,
        },
        "json_build_object" | "jsonb_build_object" => ExprInference {
            nullable: Some(false),
            ts_type: Some(infer_json_build_object_type(&call.args, context)),
        },
        "json_agg" | "jsonb_agg" | "json_agg_strict" | "jsonb_agg_strict" => {
            let element_type = call
                .args
                .first()
                .and_then(|arg| infer_expression(arg, context).ts_type)
                .unwrap_or_else(|| "unknown".to_string());

            ExprInference {
                nullable: Some(true),
                ts_type: Some(format!("{}[]", array_element_ts_type(&element_type))),
            }
        }
        name if is_known_nullable_aggregate(name) => ExprInference {
            nullable: Some(true),
            ts_type: None,
        },
        _ => ExprInference::default(),
    }
}

fn infer_type_cast(cast: &protobuf::TypeCast, context: &QueryContext) -> ExprInference {
    let Some(argument) = cast.arg.as_deref() else {
        return ExprInference::default();
    };

    let mut inference = infer_expression(argument, context);
    let type_name = render_type_name(cast.type_name.as_ref());

    match type_name.as_deref() {
        Some("json") | Some("jsonb") => {
            if let Some(value) = string_literal(argument) {
                inference.ts_type = Some(match value {
                    "[]" => "unknown[]".to_string(),
                    "{}" => "Record<string, unknown>".to_string(),
                    _ => "unknown".to_string(),
                });
            } else if inference.ts_type.is_none() {
                inference.ts_type = Some("unknown".to_string());
            }
        }
        _ => {
            inference.ts_type = None;
        }
    }

    inference
}

fn infer_json_build_object_type(args: &[protobuf::Node], context: &QueryContext) -> String {
    if !args.len().is_multiple_of(2) {
        return "Record<string, unknown>".to_string();
    }

    let mut members = Vec::with_capacity(args.len() / 2);
    let mut index = 0;

    while index < args.len() {
        let Some(key) = string_literal(&args[index]) else {
            return "Record<string, unknown>".to_string();
        };
        let value_type = infer_expression(&args[index + 1], context)
            .ts_type
            .unwrap_or_else(|| "unknown".to_string());
        members.push(format!("{}: {}", format_object_key(key), value_type));
        index += 2;
    }

    format!("{{ {} }}", members.join("; "))
}

fn direct_column_nullable(
    column_ref: &protobuf::ColumnRef,
    column: &ResultColumnMetadata,
    context: &QueryContext,
) -> Option<bool> {
    let mut nullable = column.nullable;

    if expression_qualifiers(column_ref)
        .iter()
        .any(|qualifier| context.nullable_labels.contains(qualifier))
    {
        nullable = Some(true);
    }

    if column
        .provenance
        .as_ref()
        .and_then(|provenance| provenance.table_name.as_ref())
        .is_some_and(|table_name| context.nullable_labels.contains(table_name))
    {
        nullable = Some(true);
    }

    let matches = matching_column_constraints(column_ref, column);
    if matches
        .iter()
        .any(|constraint| context.non_null_constraints.contains(constraint))
    {
        nullable = Some(false);
    }

    nullable
}

fn infer_select_cardinality(select: &protobuf::SelectStmt) -> QueryCardinality {
    if is_scalar_aggregate_select(select) {
        if select.having_clause.is_some() {
            QueryCardinality::ZeroOrOne
        } else {
            QueryCardinality::One
        }
    } else if is_limit_one(select) {
        QueryCardinality::ZeroOrOne
    } else if select.from_clause.is_empty() && !has_set_operation(select) {
        QueryCardinality::One
    } else {
        QueryCardinality::ZeroOrMore
    }
}

fn infer_insert_cardinality(insert: &protobuf::InsertStmt) -> QueryCardinality {
    let Some(select_stmt) = insert.select_stmt.as_deref() else {
        return QueryCardinality::ReturningMany;
    };
    let Some(PgNode::SelectStmt(select)) = select_stmt.node.as_ref() else {
        return QueryCardinality::ReturningMany;
    };

    if select.values_lists.len() == 1 && !has_set_operation(select) && select.from_clause.is_empty()
    {
        QueryCardinality::One
    } else {
        QueryCardinality::ReturningMany
    }
}

fn is_scalar_aggregate_select(select: &protobuf::SelectStmt) -> bool {
    if !select.group_clause.is_empty() || has_set_operation(select) {
        return false;
    }

    select
        .target_list
        .iter()
        .filter_map(|target| match target.node.as_ref() {
            Some(PgNode::ResTarget(target)) => target.val.as_deref(),
            _ => None,
        })
        .any(contains_known_aggregate)
}

fn contains_known_aggregate(node: &protobuf::Node) -> bool {
    match node.node.as_ref() {
        Some(PgNode::FuncCall(call)) => {
            let name = function_name(call);
            is_known_nullable_aggregate(&name) || name == "count"
        }
        Some(PgNode::CoalesceExpr(expr)) => expr.args.iter().any(contains_known_aggregate),
        Some(PgNode::TypeCast(cast)) => cast.arg.as_deref().is_some_and(contains_known_aggregate),
        Some(PgNode::AArrayExpr(array)) => array.elements.iter().any(contains_known_aggregate),
        Some(PgNode::ArrayExpr(array)) => array.elements.iter().any(contains_known_aggregate),
        _ => false,
    }
}

fn collect_nullable_labels_from_from_clause(nodes: &[protobuf::Node]) -> HashSet<String> {
    let mut nullable_labels = HashSet::new();
    for node in nodes {
        collect_source_labels(node, &mut nullable_labels);
    }
    nullable_labels
}

fn collect_source_labels(
    node: &protobuf::Node,
    nullable_labels: &mut HashSet<String>,
) -> HashSet<String> {
    match node.node.as_ref() {
        Some(PgNode::RangeVar(range_var)) => range_var_labels(range_var),
        Some(PgNode::RangeSubselect(subselect)) => subselect
            .alias
            .as_ref()
            .map(|alias| HashSet::from([alias.aliasname.clone()]))
            .unwrap_or_default(),
        Some(PgNode::RangeFunction(function)) => function
            .alias
            .as_ref()
            .map(|alias| HashSet::from([alias.aliasname.clone()]))
            .unwrap_or_default(),
        Some(PgNode::JoinExpr(join)) => {
            let left = join
                .larg
                .as_deref()
                .map(|node| collect_source_labels(node, nullable_labels))
                .unwrap_or_default();
            let right = join
                .rarg
                .as_deref()
                .map(|node| collect_source_labels(node, nullable_labels))
                .unwrap_or_default();

            match protobuf::JoinType::try_from(join.jointype).ok() {
                Some(protobuf::JoinType::JoinLeft) => nullable_labels.extend(right.iter().cloned()),
                Some(protobuf::JoinType::JoinRight) => nullable_labels.extend(left.iter().cloned()),
                Some(protobuf::JoinType::JoinFull) => {
                    nullable_labels.extend(left.iter().cloned());
                    nullable_labels.extend(right.iter().cloned());
                }
                _ => {}
            }

            left.into_iter().chain(right).collect()
        }
        _ => HashSet::new(),
    }
}

fn collect_non_null_constraints(node: Option<&protobuf::Node>) -> HashSet<ColumnConstraint> {
    let mut constraints = HashSet::new();
    if let Some(node) = node {
        collect_non_null_constraints_into(node, &mut constraints);
    }
    constraints
}

fn collect_non_null_constraints_into(
    node: &protobuf::Node,
    constraints: &mut HashSet<ColumnConstraint>,
) {
    match node.node.as_ref() {
        Some(PgNode::BoolExpr(expr))
            if matches!(
                protobuf::BoolExprType::try_from(expr.boolop),
                Ok(protobuf::BoolExprType::AndExpr)
            ) =>
        {
            for arg in &expr.args {
                collect_non_null_constraints_into(arg, constraints);
            }
        }
        Some(PgNode::NullTest(test))
            if matches!(
                protobuf::NullTestType::try_from(test.nulltesttype),
                Ok(protobuf::NullTestType::IsNotNull)
            ) =>
        {
            if let Some(argument) = test.arg.as_deref() {
                insert_column_constraints(argument, constraints);
            }
        }
        _ => {}
    }
}

fn insert_column_constraints(node: &protobuf::Node, constraints: &mut HashSet<ColumnConstraint>) {
    let Some(PgNode::ColumnRef(column_ref)) = node.node.as_ref() else {
        return;
    };

    if let Some(column) = column_name(column_ref) {
        for qualifier in expression_qualifiers(column_ref) {
            constraints.insert(ColumnConstraint {
                qualifier: Some(qualifier),
                column: column.clone(),
            });
        }

        if expression_qualifiers(column_ref).is_empty() {
            constraints.insert(ColumnConstraint {
                qualifier: None,
                column,
            });
        }
    }
}

fn matching_column_constraints(
    column_ref: &protobuf::ColumnRef,
    column: &ResultColumnMetadata,
) -> Vec<ColumnConstraint> {
    let Some(column_name) = column_name(column_ref) else {
        return Vec::new();
    };

    let mut matches = Vec::new();

    for qualifier in expression_qualifiers(column_ref) {
        matches.push(ColumnConstraint {
            qualifier: Some(qualifier),
            column: column_name.clone(),
        });
    }

    if matches.is_empty() {
        matches.push(ColumnConstraint {
            qualifier: None,
            column: column_name.clone(),
        });
    }

    if let Some(provenance) = &column.provenance {
        if let Some(table_name) = &provenance.table_name {
            matches.push(ColumnConstraint {
                qualifier: Some(table_name.clone()),
                column: column_name.clone(),
            });
        }
        if let (Some(schema_name), Some(table_name)) =
            (&provenance.schema_name, &provenance.table_name)
        {
            matches.push(ColumnConstraint {
                qualifier: Some(format!("{schema_name}.{table_name}")),
                column: column_name,
            });
        }
    }

    matches
}

fn range_var_labels(range_var: &protobuf::RangeVar) -> HashSet<String> {
    let mut labels = HashSet::new();
    labels.insert(range_var.relname.clone());

    if let Some(alias) = &range_var.alias {
        labels.insert(alias.aliasname.clone());
    }

    if !range_var.schemaname.is_empty() {
        labels.insert(format!("{}.{}", range_var.schemaname, range_var.relname));
    }

    labels
}

fn column_name(column_ref: &protobuf::ColumnRef) -> Option<String> {
    column_ref
        .fields
        .iter()
        .filter_map(identifier_from_node)
        .next_back()
}

fn expression_qualifiers(column_ref: &protobuf::ColumnRef) -> Vec<String> {
    let parts = column_ref
        .fields
        .iter()
        .filter_map(identifier_from_node)
        .collect::<Vec<_>>();

    match parts.len() {
        0 | 1 => Vec::new(),
        2 => vec![parts[0].clone()],
        _ => vec![
            parts[parts.len() - 2].clone(),
            parts[..parts.len() - 1].join("."),
        ],
    }
}

fn identifier_from_node(node: &protobuf::Node) -> Option<String> {
    match node.node.as_ref() {
        Some(PgNode::String(value)) => Some(value.sval.clone()),
        _ => None,
    }
}

fn function_name(call: &protobuf::FuncCall) -> String {
    call.funcname
        .iter()
        .filter_map(identifier_from_node)
        .collect::<Vec<_>>()
        .join(".")
        .to_ascii_lowercase()
}

fn render_type_name(type_name: Option<&protobuf::TypeName>) -> Option<String> {
    type_name.map(|type_name| {
        type_name
            .names
            .iter()
            .filter_map(identifier_from_node)
            .collect::<Vec<_>>()
            .join(".")
            .to_ascii_lowercase()
    })
}

fn string_literal(node: &protobuf::Node) -> Option<&str> {
    match node.node.as_ref() {
        Some(PgNode::AConst(constant)) => match constant.val.as_ref() {
            Some(protobuf::a_const::Val::Sval(value)) => Some(value.sval.as_str()),
            _ => None,
        },
        Some(PgNode::TypeCast(cast)) => cast.arg.as_deref().and_then(string_literal),
        _ => None,
    }
}

fn format_object_key(key: &str) -> String {
    if key
        .chars()
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_ascii_alphabetic())
        && key
            .chars()
            .all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
    {
        key.to_string()
    } else {
        format!("'{}'", key.replace('\'', "\\'"))
    }
}

fn array_element_ts_type(ts_type: &str) -> String {
    if ts_type.contains('|') || ts_type.contains('&') {
        format!("({ts_type})")
    } else {
        ts_type.to_string()
    }
}

fn has_set_operation(select: &protobuf::SelectStmt) -> bool {
    select.larg.is_some()
        || select.rarg.is_some()
        || matches!(
            protobuf::SetOperation::try_from(select.op),
            Ok(protobuf::SetOperation::SetopUnion)
                | Ok(protobuf::SetOperation::SetopIntersect)
                | Ok(protobuf::SetOperation::SetopExcept)
        )
}

fn is_limit_one(select: &protobuf::SelectStmt) -> bool {
    let Some(limit) = select.limit_count.as_deref() else {
        return false;
    };

    match limit.node.as_ref() {
        Some(PgNode::AConst(constant)) => matches!(
            constant.val.as_ref(),
            Some(protobuf::a_const::Val::Ival(value)) if value.ival == 1
        ),
        _ => false,
    }
}

fn is_known_nullable_aggregate(name: &str) -> bool {
    matches!(
        name,
        "array_agg"
            | "avg"
            | "bool_and"
            | "bool_or"
            | "json_agg"
            | "jsonb_agg"
            | "json_agg_strict"
            | "jsonb_agg_strict"
            | "max"
            | "min"
            | "string_agg"
            | "sum"
    )
}
