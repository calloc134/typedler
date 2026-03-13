use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{SourceSpan, StaticValue};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum HostKind {
    Waddler,
    PostgresJs,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeProfile {
    WaddlerNodePostgresDefault,
    PostgresJsDefault,
}

impl RuntimeProfile {
    #[must_use]
    pub fn default_for_host(host: HostKind) -> Self {
        match host {
            HostKind::Waddler => Self::PostgresJsDefault,
            HostKind::PostgresJs => Self::PostgresJsDefault,
        }
    }

    #[must_use]
    pub fn is_supported_for_host(self, host: HostKind) -> bool {
        match host {
            HostKind::Waddler => matches!(
                self,
                Self::WaddlerNodePostgresDefault | Self::PostgresJsDefault
            ),
            HostKind::PostgresJs => matches!(self, Self::PostgresJsDefault),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum DbMode {
    LiveDb,
    ShadowDb,
    OfflineCatalog,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TemplateChunk {
    pub cooked: String,
    pub raw: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct Interpolation {
    pub index: u32,
    pub span: SourceSpan,
    pub expression: FrontendExpr,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_value: Option<StaticValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TemplateLiteral {
    pub quasis: Vec<TemplateChunk>,
    pub interpolations: Vec<Interpolation>,
}

impl TemplateLiteral {
    #[must_use]
    pub fn is_well_formed(&self) -> bool {
        self.quasis.len() == self.interpolations.len() + 1
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TagEntrypoint {
    pub name: String,
    pub span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper_receiver: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WrapperEntrypoint {
    pub name: String,
    pub span: SourceSpan,
    pub max_depth: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper_receiver: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QueryEntrypoint {
    Tag(TagEntrypoint),
    Wrapper(WrapperEntrypoint),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct IdentifierExpr {
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct LiteralExpr {
    pub value: StaticValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ArrayExpr {
    pub items: Vec<FrontendExpr>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ObjectKey {
    Identifier(String),
    String(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ObjectProperty {
    pub key: ObjectKey,
    pub value: FrontendExpr,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ObjectExpr {
    pub properties: Vec<ObjectProperty>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MemberProperty {
    Identifier {
        name: String,
        span: SourceSpan,
    },
    Computed {
        expression: Box<FrontendExpr>,
        span: SourceSpan,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct MemberExpr {
    pub object: Box<FrontendExpr>,
    pub property: MemberProperty,
    pub optional: bool,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct CallArgument {
    pub spread: bool,
    pub expression: FrontendExpr,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct CallExpr {
    pub callee: Box<FrontendExpr>,
    pub arguments: Vec<CallArgument>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnknownExprReason {
    DynamicValue,
    FrontendFoldFailed,
    NonSerializableSyntax,
    UnsupportedSyntax,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct UnknownExpr {
    pub reason: UnknownExprReason,
    pub span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FrontendExpr {
    Literal(LiteralExpr),
    Array(ArrayExpr),
    Object(ObjectExpr),
    Identifier(IdentifierExpr),
    Member(MemberExpr),
    Call(CallExpr),
    Unknown(UnknownExpr),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct QueryCandidate {
    pub id: String,
    pub host: HostKind,
    pub runtime_profile: RuntimeProfile,
    pub entrypoint: QueryEntrypoint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation_site: Option<TypeAnnotationSite>,
    pub sql_span: SourceSpan,
    pub template: TemplateLiteral,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TypeAnnotationModelVersion {
    V1,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TypeAnnotationKeyword {
    String,
    Number,
    Boolean,
    Null,
    Unknown,
    Void,
    Bigint,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TypeAnnotationBuiltinReferenceKind {
    Record,
    Uint8Array,
    Date,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TypeAnnotationUnsupportedReason {
    UnsupportedTypeArgumentArity,
    NonObjectRoot,
    NamedReference,
    QualifiedReference,
    UnsupportedBuiltinReference,
    IntersectionType,
    ConditionalType,
    IndexedAccessType,
    MappedType,
    TupleType,
    FunctionType,
    UnsupportedMember,
    UnsupportedPropertyKey,
    MissingPropertyType,
    UnsupportedLiteral,
    UnsupportedSyntax,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ComparableTypeAnnotationProperty {
    pub name: String,
    pub optional: bool,
    pub annotation: ComparableTypeAnnotationNode,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ComparableTypeAnnotationNode {
    Object {
        properties: Vec<ComparableTypeAnnotationProperty>,
    },
    Union {
        members: Vec<ComparableTypeAnnotationNode>,
    },
    Array {
        element: Box<ComparableTypeAnnotationNode>,
    },
    StringLiteral {
        value: String,
    },
    NumberLiteral {
        raw: String,
    },
    BooleanLiteral {
        value: bool,
    },
    Keyword {
        keyword: TypeAnnotationKeyword,
    },
    BuiltinReference {
        name: TypeAnnotationBuiltinReferenceKind,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        type_arguments: Vec<ComparableTypeAnnotationNode>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExistingTypeAnnotation {
    Comparable {
        version: TypeAnnotationModelVersion,
        properties: Vec<ComparableTypeAnnotationProperty>,
    },
    Unsupported {
        version: TypeAnnotationModelVersion,
        reason: TypeAnnotationUnsupportedReason,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct TypeAnnotationSite {
    pub tag_span: SourceSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_argument_span: Option<SourceSpan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_argument_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing_annotation: Option<ExistingTypeAnnotation>,
}
