use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::SourceSpan;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCategory {
    UnsupportedHelperPattern,
    DynamicShapeNotEnumerable,
    WrapperTargetNotConfigured,
    UnsupportedSqlSyntax,
    ParserVersionMismatch,
    DbMetadataUnavailable,
    AnalysisTimeout,
    AnalysisPrecisionDegraded,
    MissingTypeAnnotation,
    IncorrectTypeAnnotation,
    InvalidTypeAnnotation,
}

impl DiagnosticCategory {
    #[must_use]
    pub const fn default_severity(self) -> DiagnosticSeverity {
        match self {
            Self::UnsupportedHelperPattern
            | Self::DynamicShapeNotEnumerable
            | Self::UnsupportedSqlSyntax
            | Self::ParserVersionMismatch
            | Self::MissingTypeAnnotation
            | Self::IncorrectTypeAnnotation
            | Self::InvalidTypeAnnotation => DiagnosticSeverity::Error,
            Self::WrapperTargetNotConfigured
            | Self::DbMetadataUnavailable
            | Self::AnalysisTimeout
            | Self::AnalysisPrecisionDegraded => DiagnosticSeverity::Warning,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RelatedSpan {
    pub span: SourceSpan,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct DiagnosticSuggestion {
    pub message: String,
    pub replacement: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct Diagnostic {
    pub category: DiagnosticCategory,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub primary_span: SourceSpan,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related_spans: Vec<RelatedSpan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<DiagnosticSuggestion>,
}

impl Diagnostic {
    #[must_use]
    pub fn new(
        category: DiagnosticCategory,
        message: impl Into<String>,
        primary_span: SourceSpan,
    ) -> Self {
        Self {
            category,
            severity: category.default_severity(),
            message: message.into(),
            primary_span,
            related_spans: Vec::new(),
            notes: Vec::new(),
            suggestion: None,
        }
    }
}
