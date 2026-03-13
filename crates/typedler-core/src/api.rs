use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Error as JsonError;
use thiserror::Error;

use crate::{
    db_analysis::DbAnalysisSession, lowering::analyze_candidate, DbMode, Diagnostic, HostKind,
    LoweredQuery, QueryCandidate, QueryEntrypoint, RuntimeProfile, SourceFile, TypeAnnotationSite,
};

pub const PROTOCOL_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct AnalyzeRequest {
    pub protocol_version: u32,
    pub file: SourceFile,
    pub db_mode: DbMode,
    pub candidates: Vec<QueryCandidate>,
}

impl AnalyzeRequest {
    pub fn validate(&self) -> Result<(), RequestValidationError> {
        if self.protocol_version != PROTOCOL_VERSION {
            return Err(RequestValidationError::UnsupportedProtocolVersion {
                expected: PROTOCOL_VERSION,
                found: self.protocol_version,
            });
        }

        if self.candidates.is_empty() {
            return Err(RequestValidationError::EmptyCandidateList);
        }

        let mut seen_ids = BTreeSet::new();

        for candidate in &self.candidates {
            if !seen_ids.insert(candidate.id.as_str()) {
                return Err(RequestValidationError::DuplicateCandidateId {
                    candidate_id: candidate.id.clone(),
                });
            }

            if !candidate
                .runtime_profile
                .is_supported_for_host(candidate.host)
            {
                return Err(RequestValidationError::UnsupportedRuntimeProfile {
                    candidate_id: candidate.id.clone(),
                    host: candidate.host,
                    runtime_profile: candidate.runtime_profile,
                });
            }

            if !candidate.sql_span.is_valid() {
                return Err(RequestValidationError::InvalidSpan {
                    context: format!("candidate {}", candidate.id),
                });
            }

            if let Some(annotation_site) = &candidate.annotation_site {
                validate_annotation_site(annotation_site, candidate)?;
            }

            if !candidate.template.is_well_formed() {
                return Err(RequestValidationError::InvalidTemplateArity {
                    candidate_id: candidate.id.clone(),
                    quasis: candidate.template.quasis.len(),
                    interpolations: candidate.template.interpolations.len(),
                });
            }

            for quasi in &candidate.template.quasis {
                if !quasi.span.is_valid() {
                    return Err(RequestValidationError::InvalidSpan {
                        context: format!("template chunk in candidate {}", candidate.id),
                    });
                }
            }

            for interpolation in &candidate.template.interpolations {
                if !interpolation.span.is_valid() {
                    return Err(RequestValidationError::InvalidSpan {
                        context: format!(
                            "interpolation {} in candidate {}",
                            interpolation.index, candidate.id
                        ),
                    });
                }
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct AnalyzeResponse {
    pub protocol_version: u32,
    pub file: SourceFile,
    pub db_mode: DbMode,
    pub results: Vec<QueryAnalysis>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct QueryAnalysis {
    pub candidate_id: String,
    pub host: HostKind,
    pub entrypoint: QueryEntrypoint,
    pub lowered: LoweredQuery,
    pub parse: ParseResult,
    pub analysis: DbAnalysisResult,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
}

impl QueryAnalysis {
    #[must_use]
    pub fn pending(candidate: &QueryCandidate, db_mode: DbMode) -> Self {
        Self {
            candidate_id: candidate.id.clone(),
            host: candidate.host,
            entrypoint: candidate.entrypoint.clone(),
            lowered: LoweredQuery::not_run(),
            parse: ParseResult::not_run(),
            analysis: DbAnalysisResult::not_run(db_mode),
            diagnostics: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ParserBaseline {
    Pg17,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ParseStatus {
    NotRun,
    Parsed,
    UnsupportedSqlSyntax,
    ParserVersionMismatch,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ParseResult {
    pub status: ParseStatus,
    pub baseline: ParserBaseline,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalized_sql: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl ParseResult {
    #[must_use]
    pub fn not_run() -> Self {
        Self {
            status: ParseStatus::NotRun,
            baseline: ParserBaseline::Pg17,
            normalized_sql: None,
            fingerprint: None,
            detail: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStatus {
    NotRun,
    Succeeded,
    DbMetadataUnavailable,
    TimedOut,
    PrecisionDegraded,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QueryCardinality {
    ZeroOrMore,
    ZeroOrOne,
    One,
    ReturningMany,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ParameterMetadata {
    pub position: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pg_type_oid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pg_type_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ColumnProvenance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_oid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute_number: Option<i16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ResultColumnMetadata {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pg_type_oid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pg_type_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nullable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ts_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<ColumnProvenance>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct DbAnalysisResult {
    pub status: AnalysisStatus,
    pub db_mode: DbMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<ParameterMetadata>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub result_columns: Vec<ResultColumnMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cardinality: Option<QueryCardinality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_fingerprint: Option<String>,
}

impl DbAnalysisResult {
    #[must_use]
    pub fn not_run(db_mode: DbMode) -> Self {
        Self {
            status: AnalysisStatus::NotRun,
            db_mode,
            parameters: Vec::new(),
            result_columns: Vec::new(),
            cardinality: None,
            schema_fingerprint: None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RequestValidationError {
    #[error("unsupported protocol version {found}; expected {expected}")]
    UnsupportedProtocolVersion { expected: u32, found: u32 },
    #[error("at least one SQL candidate is required")]
    EmptyCandidateList,
    #[error("candidate id must be unique: {candidate_id}")]
    DuplicateCandidateId { candidate_id: String },
    #[error(
        "candidate {candidate_id} has runtime profile {runtime_profile:?} which is not supported for host {host:?}"
    )]
    UnsupportedRuntimeProfile {
        candidate_id: String,
        host: HostKind,
        runtime_profile: RuntimeProfile,
    },
    #[error(
        "template arity mismatch for candidate {candidate_id}: {quasis} quasis vs {interpolations} interpolations"
    )]
    InvalidTemplateArity {
        candidate_id: String,
        quasis: usize,
        interpolations: usize,
    },
    #[error("invalid source span in {context}")]
    InvalidSpan { context: String },
    #[error("invalid annotation payload in {context}")]
    InvalidAnnotationPayload { context: String },
}

fn validate_annotation_site(
    annotation_site: &TypeAnnotationSite,
    candidate: &QueryCandidate,
) -> Result<(), RequestValidationError> {
    if !annotation_site.tag_span.is_valid() {
        return Err(RequestValidationError::InvalidSpan {
            context: format!("annotation tag span in candidate {}", candidate.id),
        });
    }

    if let Some(type_argument_span) = annotation_site.type_argument_span {
        if !type_argument_span.is_valid() {
            return Err(RequestValidationError::InvalidSpan {
                context: format!("annotation type arguments in candidate {}", candidate.id),
            });
        }
    } else if annotation_site.type_argument_text.is_some() {
        return Err(RequestValidationError::InvalidAnnotationPayload {
            context: format!(
                "annotation type argument text without span in candidate {}",
                candidate.id
            ),
        });
    }

    if annotation_site.type_argument_span.is_none() && annotation_site.existing_annotation.is_some()
    {
        return Err(RequestValidationError::InvalidAnnotationPayload {
            context: format!(
                "annotation structured representation without span in candidate {}",
                candidate.id
            ),
        });
    }

    if let Some(type_argument_text) = &annotation_site.type_argument_text {
        if type_argument_text.trim().is_empty() {
            return Err(RequestValidationError::InvalidAnnotationPayload {
                context: format!(
                    "annotation type argument text is empty in candidate {}",
                    candidate.id
                ),
            });
        }
    }

    Ok(())
}

pub fn analyze(request: AnalyzeRequest) -> Result<AnalyzeResponse, RequestValidationError> {
    request.validate()?;

    let mut db_session = DbAnalysisSession::new(request.db_mode);
    let results = request
        .candidates
        .iter()
        .map(|candidate| analyze_candidate(candidate, &mut db_session))
        .collect();

    Ok(AnalyzeResponse {
        protocol_version: PROTOCOL_VERSION,
        file: request.file,
        db_mode: request.db_mode,
        results,
    })
}

#[derive(Debug, Error)]
pub enum AnalyzeJsonError {
    #[error("failed to decode AnalyzeRequest JSON: {0}")]
    Decode(JsonError),
    #[error("request validation failed: {0}")]
    Validate(RequestValidationError),
    #[error("failed to encode AnalyzeResponse JSON: {0}")]
    Encode(JsonError),
}

pub fn analyze_request_json(request_json: &str) -> Result<String, AnalyzeJsonError> {
    let request: AnalyzeRequest =
        serde_json::from_str(request_json).map_err(AnalyzeJsonError::Decode)?;
    let response = analyze(request).map_err(AnalyzeJsonError::Validate)?;
    serde_json::to_string(&response).map_err(AnalyzeJsonError::Encode)
}
