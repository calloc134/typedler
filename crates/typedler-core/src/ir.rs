use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{HostKind, SourceSpan, StaticValue, TextRange};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
pub struct SqlIr {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fragments: Vec<SqlFragment>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TextFragment {
    pub text: String,
    pub source_span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ValueParam {
    pub position: u32,
    pub source_span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_hint: Option<StaticValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct IdentifierPart {
    pub text: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct IdentifierFragment {
    pub parts: Vec<IdentifierPart>,
    pub source_span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct DefaultToken {
    pub source_span: SourceSpan,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnsupportedConstructKind {
    Append,
    ConditionalBuild,
    DynamicIdentifier,
    DynamicObjectShape,
    DynamicValuesShape,
    NestedFragment,
    Raw,
    Unsafe,
    UnknownHelper,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct UnsupportedHostConstruct {
    pub host: HostKind,
    pub kind: UnsupportedConstructKind,
    pub source_span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ValuesCell {
    ValueParam(ValueParam),
    DefaultToken(DefaultToken),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ValuesRow {
    pub cells: Vec<ValuesCell>,
    pub source_span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ValuesMatrix {
    pub rows: Vec<ValuesRow>,
    pub source_span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SqlFragment {
    Text(TextFragment),
    ValueParam(ValueParam),
    IdentifierFragment(IdentifierFragment),
    ValuesMatrix(ValuesMatrix),
    DefaultToken(DefaultToken),
    UnsupportedHostConstruct(UnsupportedHostConstruct),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceMapOrigin {
    Text,
    ValueParam,
    IdentifierFragment,
    ValuesMatrix,
    DefaultToken,
    UnsupportedHostConstruct,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SourceMapEntry {
    pub fragment_index: u32,
    pub lowered_range: TextRange,
    pub source_span: SourceSpan,
    pub origin: SourceMapOrigin,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct PositionalParam {
    pub position: u32,
    pub source_span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_hint: Option<StaticValue>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoweringStatus {
    NotRun,
    Lowered,
    Degraded,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct LoweredQuery {
    pub status: LoweringStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sql: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positional_params: Vec<PositionalParam>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_map: Vec<SourceMapEntry>,
    #[serde(default)]
    pub ir: SqlIr,
}

impl LoweredQuery {
    #[must_use]
    pub fn not_run() -> Self {
        Self {
            status: LoweringStatus::NotRun,
            sql: None,
            positional_params: Vec::new(),
            source_map: Vec::new(),
            ir: SqlIr::default(),
        }
    }
}
