use crate::{
    Diagnostic, DiagnosticCategory, LoweredQuery, LoweringStatus, ParseResult, ParseStatus,
    ParserBaseline, SourceSpan,
};

pub(crate) struct ParseOutcome {
    pub result: ParseResult,
    pub diagnostics: Vec<Diagnostic>,
}

pub(crate) fn analyze_lowered_query(lowered: &LoweredQuery, sql_span: SourceSpan) -> ParseOutcome {
    if !matches!(lowered.status, LoweringStatus::Lowered) {
        return ParseOutcome {
            result: ParseResult::not_run(),
            diagnostics: Vec::new(),
        };
    }

    let Some(sql) = lowered.sql.as_deref() else {
        return ParseOutcome {
            result: ParseResult::not_run(),
            diagnostics: Vec::new(),
        };
    };

    if let Err(error) = pg_query::parse(sql) {
        return classify_failure(sql, sql_span, "parse", &error);
    }

    let normalized_sql = match pg_query::normalize(sql) {
        Ok(normalized_sql) => normalized_sql,
        Err(error) => return classify_failure(sql, sql_span, "normalize", &error),
    };

    let fingerprint = match pg_query::fingerprint(sql) {
        Ok(fingerprint) => fingerprint.hex,
        Err(error) => return classify_failure(sql, sql_span, "fingerprint", &error),
    };

    ParseOutcome {
        result: ParseResult {
            status: ParseStatus::Parsed,
            baseline: ParserBaseline::Pg17,
            normalized_sql: Some(normalized_sql),
            fingerprint: Some(fingerprint),
            detail: None,
        },
        diagnostics: Vec::new(),
    }
}

fn classify_failure(
    sql: &str,
    sql_span: SourceSpan,
    stage: &str,
    error: &pg_query::Error,
) -> ParseOutcome {
    let detail = format!("{stage} failed: {}", parser_error_message(error));
    let (status, category, message, extra_note) = if looks_like_pg18_returning_alias_syntax(sql) {
        (
            ParseStatus::ParserVersionMismatch,
            DiagnosticCategory::ParserVersionMismatch,
            "SQL uses syntax beyond the PG17 parser baseline",
            Some("The current parser baseline is PostgreSQL 17; this query appears to use PostgreSQL 18 RETURNING alias syntax.".to_string()),
        )
    } else {
        (
            ParseStatus::UnsupportedSqlSyntax,
            DiagnosticCategory::UnsupportedSqlSyntax,
            "SQL could not be parsed by the PG17 parser baseline",
            None,
        )
    };

    let mut diagnostic = Diagnostic::new(category, message, sql_span);
    diagnostic.notes.push(detail.clone());
    if let Some(extra_note) = extra_note {
        diagnostic.notes.push(extra_note);
    }

    ParseOutcome {
        result: ParseResult {
            status,
            baseline: ParserBaseline::Pg17,
            normalized_sql: None,
            fingerprint: None,
            detail: Some(detail),
        },
        diagnostics: vec![diagnostic],
    }
}

fn parser_error_message(error: &pg_query::Error) -> String {
    match error {
        pg_query::Error::Parse(message)
        | pg_query::Error::Scan(message)
        | pg_query::Error::Split(message)
        | pg_query::Error::InvalidJson(message) => message.clone(),
        other => other.to_string(),
    }
}

fn looks_like_pg18_returning_alias_syntax(sql: &str) -> bool {
    let sql = sql.to_ascii_uppercase();
    sql.contains("RETURNING WITH (OLD AS")
        || sql.contains("RETURNING WITH (NEW AS")
        || sql.contains("RETURNING WITH (OLD AS ")
        || sql.contains("RETURNING WITH (NEW AS ")
}
