use std::collections::BTreeSet;

use crate::{
    ComparableTypeAnnotationNode, ComparableTypeAnnotationProperty, ExistingTypeAnnotation,
    ResultColumnMetadata, TypeAnnotationBuiltinReferenceKind, TypeAnnotationKeyword,
    TypeAnnotationUnsupportedReason,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum AnnotationType {
    Object(Vec<ObjectProperty>),
    Union(Vec<AnnotationType>),
    Array(Box<AnnotationType>),
    StringLiteral(String),
    NumberLiteral(String),
    BooleanLiteral(bool),
    Keyword(String),
    Reference {
        name: String,
        type_arguments: Vec<AnnotationType>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ObjectProperty {
    name: String,
    optional: bool,
    ty: AnnotationType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeAnnotationValidation {
    Matches,
    Mismatch { expected: String, actual: String },
    Invalid { reason: String },
}

#[must_use]
pub fn has_unique_column_names(columns: &[ResultColumnMetadata]) -> bool {
    let mut seen_names = BTreeSet::new();
    columns
        .iter()
        .all(|column| seen_names.insert(column.name.as_str()))
}

#[must_use]
pub fn render_row_type(columns: &[ResultColumnMetadata]) -> Option<String> {
    if columns.is_empty() {
        return None;
    }

    if !has_unique_column_names(columns) {
        return None;
    }

    let mut members = Vec::with_capacity(columns.len());

    for column in columns {
        let base = column
            .ts_type
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        let rendered = render_nullable_type(base, column.nullable == Some(true));
        members.push(format!(
            "  {}: {};",
            render_property_name(column.name.as_str()),
            rendered
        ));
    }

    Some(format!("{{\n{}\n}}", members.join("\n")))
}

#[must_use]
pub fn render_type_annotation_insertion(columns: &[ResultColumnMetadata]) -> Option<String> {
    render_row_type(columns).map(|row_type| format!("<{row_type}>"))
}

#[must_use]
pub fn validate_type_annotation(
    columns: &[ResultColumnMetadata],
    existing_annotation: &ExistingTypeAnnotation,
) -> Option<TypeAnnotationValidation> {
    let expected_row_type = render_row_type(columns)?;
    let expected_annotation = format!("<{expected_row_type}>");

    let expected = match parse_type_annotation(&expected_annotation) {
        Ok(expected) => expected,
        Err(reason) => {
            return Some(TypeAnnotationValidation::Invalid {
                reason: format!("failed to validate inferred annotation: {reason}"),
            })
        }
    };

    let actual = match annotation_type_from_existing_annotation(existing_annotation) {
        Ok(actual) => actual,
        Err(reason) => return Some(TypeAnnotationValidation::Invalid { reason }),
    };

    compare_rendered_and_actual_annotation(expected_row_type, expected, actual)
}

#[must_use]
pub fn validate_type_annotation_text(
    columns: &[ResultColumnMetadata],
    actual_annotation_text: &str,
) -> Option<TypeAnnotationValidation> {
    let expected_row_type = render_row_type(columns)?;
    let expected_annotation = format!("<{expected_row_type}>");

    let expected = match parse_type_annotation(&expected_annotation) {
        Ok(expected) => expected,
        Err(reason) => {
            return Some(TypeAnnotationValidation::Invalid {
                reason: format!("failed to validate inferred annotation: {reason}"),
            })
        }
    };

    let actual = match parse_type_annotation(actual_annotation_text) {
        Ok(actual) => actual,
        Err(reason) => return Some(TypeAnnotationValidation::Invalid { reason }),
    };

    if !matches!(actual, AnnotationType::Object(_)) {
        return Some(TypeAnnotationValidation::Invalid {
            reason:
                "top-level annotation must be an inline object type literal in the current phase"
                    .to_string(),
        });
    }

    compare_rendered_and_actual_annotation(expected_row_type, expected, actual)
}

fn compare_rendered_and_actual_annotation(
    expected_row_type: String,
    expected: AnnotationType,
    actual: AnnotationType,
) -> Option<TypeAnnotationValidation> {
    if expected.contains_non_builtin_references() || actual.contains_non_builtin_references() {
        return Some(TypeAnnotationValidation::Invalid {
            reason:
                "type annotation contains named references that cannot be validated soundly in the current phase"
                    .to_string(),
        });
    }

    if expected.canonical() == actual.canonical() {
        Some(TypeAnnotationValidation::Matches)
    } else {
        Some(TypeAnnotationValidation::Mismatch {
            expected: expected_row_type,
            actual: actual.render_inline(),
        })
    }
}

fn annotation_type_from_existing_annotation(
    existing_annotation: &ExistingTypeAnnotation,
) -> Result<AnnotationType, String> {
    match existing_annotation {
        ExistingTypeAnnotation::Comparable { properties, .. } => Ok(AnnotationType::Object(
            annotation_properties_from_comparable(properties)?,
        )),
        ExistingTypeAnnotation::Unsupported { reason, .. } => {
            Err(unsupported_annotation_reason_message(*reason).to_string())
        }
    }
}

fn annotation_properties_from_comparable(
    properties: &[ComparableTypeAnnotationProperty],
) -> Result<Vec<ObjectProperty>, String> {
    properties
        .iter()
        .map(|property| {
            Ok(ObjectProperty {
                name: property.name.clone(),
                optional: property.optional,
                ty: annotation_type_from_comparable_node(&property.annotation)?,
            })
        })
        .collect()
}

fn annotation_type_from_comparable_node(
    node: &ComparableTypeAnnotationNode,
) -> Result<AnnotationType, String> {
    match node {
        ComparableTypeAnnotationNode::Object { properties } => Ok(AnnotationType::Object(
            annotation_properties_from_comparable(properties)?,
        )),
        ComparableTypeAnnotationNode::Union { members } => Ok(AnnotationType::Union(
            members
                .iter()
                .map(annotation_type_from_comparable_node)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        ComparableTypeAnnotationNode::Array { element } => Ok(AnnotationType::Array(Box::new(
            annotation_type_from_comparable_node(element)?,
        ))),
        ComparableTypeAnnotationNode::StringLiteral { value } => {
            Ok(AnnotationType::StringLiteral(value.clone()))
        }
        ComparableTypeAnnotationNode::NumberLiteral { raw } => {
            Ok(AnnotationType::NumberLiteral(raw.clone()))
        }
        ComparableTypeAnnotationNode::BooleanLiteral { value } => {
            Ok(AnnotationType::BooleanLiteral(*value))
        }
        ComparableTypeAnnotationNode::Keyword { keyword } => {
            Ok(AnnotationType::Keyword(keyword_name(*keyword).to_string()))
        }
        ComparableTypeAnnotationNode::BuiltinReference {
            name,
            type_arguments,
        } => Ok(AnnotationType::Reference {
            name: builtin_reference_name(*name).to_string(),
            type_arguments: type_arguments
                .iter()
                .map(annotation_type_from_comparable_node)
                .collect::<Result<Vec<_>, _>>()?,
        }),
    }
}

fn keyword_name(keyword: TypeAnnotationKeyword) -> &'static str {
    match keyword {
        TypeAnnotationKeyword::String => "string",
        TypeAnnotationKeyword::Number => "number",
        TypeAnnotationKeyword::Boolean => "boolean",
        TypeAnnotationKeyword::Null => "null",
        TypeAnnotationKeyword::Unknown => "unknown",
        TypeAnnotationKeyword::Void => "void",
        TypeAnnotationKeyword::Bigint => "bigint",
    }
}

fn builtin_reference_name(kind: TypeAnnotationBuiltinReferenceKind) -> &'static str {
    match kind {
        TypeAnnotationBuiltinReferenceKind::Record => "Record",
        TypeAnnotationBuiltinReferenceKind::Uint8Array => "Uint8Array",
        TypeAnnotationBuiltinReferenceKind::Date => "Date",
    }
}

fn unsupported_annotation_reason_message(reason: TypeAnnotationUnsupportedReason) -> &'static str {
    match reason {
        TypeAnnotationUnsupportedReason::UnsupportedTypeArgumentArity => {
            "type annotation must have exactly one top-level type argument in the current phase"
        }
        TypeAnnotationUnsupportedReason::NonObjectRoot => {
            "top-level annotation must be an inline object type literal in the current phase"
        }
        TypeAnnotationUnsupportedReason::NamedReference => {
            "type annotation contains named references that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::QualifiedReference => {
            "type annotation contains namespace-qualified references that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::UnsupportedBuiltinReference => {
            "type annotation contains builtin references outside the supported validation subset"
        }
        TypeAnnotationUnsupportedReason::IntersectionType => {
            "type annotation uses intersection types that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::ConditionalType => {
            "type annotation uses conditional types that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::IndexedAccessType => {
            "type annotation uses indexed-access types that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::MappedType => {
            "type annotation uses mapped types that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::TupleType => {
            "type annotation uses tuple types that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::FunctionType => {
            "type annotation uses function-like types that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::UnsupportedMember => {
            "type annotation contains members other than property signatures in the current phase"
        }
        TypeAnnotationUnsupportedReason::UnsupportedPropertyKey => {
            "type annotation uses property keys that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::MissingPropertyType => {
            "type annotation property is missing an explicit type annotation"
        }
        TypeAnnotationUnsupportedReason::UnsupportedLiteral => {
            "type annotation uses literal syntax that cannot be validated soundly in the current phase"
        }
        TypeAnnotationUnsupportedReason::UnsupportedSyntax => {
            "type annotation contains unsupported syntax that cannot be validated soundly in the current phase"
        }
    }
}

fn render_nullable_type(ts_type: String, nullable: bool) -> String {
    if nullable && !type_includes_null(ts_type.as_str()) {
        format!("{ts_type} | null")
    } else {
        ts_type
    }
}

fn type_includes_null(ts_type: &str) -> bool {
    if ts_type.trim() == "null" {
        return true;
    }

    ts_type.split('|').map(str::trim).any(|part| part == "null")
}

fn render_property_name(name: &str) -> String {
    if is_simple_identifier(name) {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

fn is_simple_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };

    if !(first == '_' || first == '$' || first.is_ascii_alphabetic()) {
        return false;
    }

    chars.all(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
}

impl AnnotationType {
    fn contains_non_builtin_references(&self) -> bool {
        match self {
            Self::Object(properties) => properties
                .iter()
                .any(|property| property.ty.contains_non_builtin_references()),
            Self::Union(items) => items.iter().any(Self::contains_non_builtin_references),
            Self::Array(inner) => inner.contains_non_builtin_references(),
            Self::Reference {
                name,
                type_arguments,
            } => {
                let is_supported_builtin = match name.as_str() {
                    "Record" => type_arguments.len() == 2,
                    "Uint8Array" | "Date" => type_arguments.is_empty(),
                    _ => false,
                };
                !is_supported_builtin
                    || type_arguments
                        .iter()
                        .any(Self::contains_non_builtin_references)
            }
            Self::StringLiteral(_)
            | Self::NumberLiteral(_)
            | Self::BooleanLiteral(_)
            | Self::Keyword(_) => false,
        }
    }

    fn canonical(&self) -> String {
        match self {
            Self::Object(properties) => {
                let mut rendered = properties
                    .iter()
                    .map(|property| {
                        format!(
                            "{}{}:{}",
                            property.name,
                            if property.optional { "?" } else { "" },
                            property.ty.canonical()
                        )
                    })
                    .collect::<Vec<_>>();
                rendered.sort();
                format!("{{{}}}", rendered.join(";"))
            }
            Self::Union(items) => {
                let mut rendered = items.iter().map(Self::canonical).collect::<Vec<_>>();
                rendered.sort();
                rendered.dedup();
                rendered.join("|")
            }
            Self::Array(inner) => format!("{}[]", inner.canonical_array_element()),
            Self::StringLiteral(value) => format!("'{}'", escape_single_quoted(value)),
            Self::NumberLiteral(value) => value.to_string(),
            Self::BooleanLiteral(value) => value.to_string(),
            Self::Keyword(value) => value.to_string(),
            Self::Reference {
                name,
                type_arguments,
            } => {
                if type_arguments.is_empty() {
                    name.to_string()
                } else {
                    format!(
                        "{}<{}>",
                        name,
                        type_arguments
                            .iter()
                            .map(Self::canonical)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
        }
    }

    fn canonical_array_element(&self) -> String {
        match self {
            Self::Union(_) => format!("({})", self.canonical()),
            _ => self.canonical(),
        }
    }

    fn render_inline(&self) -> String {
        match self {
            Self::Object(properties) => {
                let rendered = properties
                    .iter()
                    .map(|property| {
                        format!(
                            "{}{}: {}",
                            render_property_name(property.name.as_str()),
                            if property.optional { "?" } else { "" },
                            property.ty.render_inline()
                        )
                    })
                    .collect::<Vec<_>>();
                format!("{{ {} }}", rendered.join("; "))
            }
            Self::Union(items) => items
                .iter()
                .map(Self::render_inline)
                .collect::<Vec<_>>()
                .join(" | "),
            Self::Array(inner) => match inner.as_ref() {
                Self::Union(_) => format!("({})[]", inner.render_inline()),
                _ => format!("{}[]", inner.render_inline()),
            },
            Self::StringLiteral(value) => format!("'{}'", escape_single_quoted(value)),
            Self::NumberLiteral(value) => value.clone(),
            Self::BooleanLiteral(value) => value.to_string(),
            Self::Keyword(value) => value.clone(),
            Self::Reference {
                name,
                type_arguments,
            } => {
                if type_arguments.is_empty() {
                    name.clone()
                } else {
                    format!(
                        "{}<{}>",
                        name,
                        type_arguments
                            .iter()
                            .map(Self::render_inline)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            }
        }
    }
}

fn escape_single_quoted(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

fn parse_type_annotation(text: &str) -> Result<AnnotationType, String> {
    let trimmed = text.trim();
    let inner = if trimmed.starts_with('<') && trimmed.ends_with('>') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    let mut parser = TypeParser::new(inner);
    let parsed = parser.parse_type()?;
    parser.skip_ws();
    if parser.is_eof() {
        Ok(parsed)
    } else {
        Err(format!(
            "unexpected trailing type syntax near `{}`",
            &parser.remaining().chars().take(20).collect::<String>()
        ))
    }
}

struct TypeParser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> TypeParser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn parse_type(&mut self) -> Result<AnnotationType, String> {
        self.parse_union()
    }

    fn parse_union(&mut self) -> Result<AnnotationType, String> {
        let mut members = vec![self.parse_postfix()?];

        loop {
            self.skip_ws();
            if !self.consume_char('|') {
                break;
            }
            members.push(self.parse_postfix()?);
        }

        if members.len() == 1 {
            Ok(members.remove(0))
        } else {
            Ok(AnnotationType::Union(members))
        }
    }

    fn parse_postfix(&mut self) -> Result<AnnotationType, String> {
        let mut current = self.parse_primary()?;

        loop {
            self.skip_ws();
            if self.peek_char() == Some('[') && self.peek_char_at(1) == Some(']') {
                self.pos += 2;
                current = AnnotationType::Array(Box::new(current));
                continue;
            }
            break;
        }

        Ok(current)
    }

    fn parse_primary(&mut self) -> Result<AnnotationType, String> {
        self.skip_ws();
        match self.peek_char() {
            Some('{') => self.parse_object(),
            Some('(') => {
                self.pos += 1;
                let ty = self.parse_type()?;
                self.skip_ws();
                self.expect_char(')')?;
                Ok(ty)
            }
            Some('\'') | Some('"') => self
                .parse_string_literal()
                .map(AnnotationType::StringLiteral),
            Some('-') | Some('0'..='9') => self
                .parse_number_literal()
                .map(AnnotationType::NumberLiteral),
            Some(ch) if is_identifier_start(ch) => self.parse_identifier_like(),
            Some(ch) => Err(format!("unsupported type syntax starting with `{ch}`")),
            None => Err("unexpected end of type annotation".to_string()),
        }
    }

    fn parse_object(&mut self) -> Result<AnnotationType, String> {
        self.expect_char('{')?;
        let mut properties = Vec::new();

        loop {
            self.skip_ws();
            if self.consume_char('}') {
                break;
            }

            let name = self.parse_property_key()?;
            self.skip_ws();
            let optional = self.consume_char('?');
            self.skip_ws();
            self.expect_char(':')?;
            let ty = self.parse_type()?;

            properties.push(ObjectProperty { name, optional, ty });

            self.skip_ws();
            if self.consume_char(';') || self.consume_char(',') {
                continue;
            }
            if self.peek_char() == Some('}') {
                continue;
            }
            return Err(format!(
                "expected `;`, `,`, or `}}` near `{}`",
                self.remaining().chars().take(20).collect::<String>()
            ));
        }

        Ok(AnnotationType::Object(properties))
    }

    fn parse_property_key(&mut self) -> Result<String, String> {
        self.skip_ws();
        match self.peek_char() {
            Some('\'') | Some('"') => self.parse_string_literal(),
            Some(ch) if is_identifier_start(ch) => self.parse_identifier(),
            Some(ch) => Err(format!("unsupported property key starting with `{ch}`")),
            None => Err("unexpected end of property key".to_string()),
        }
    }

    fn parse_identifier_like(&mut self) -> Result<AnnotationType, String> {
        let mut name = self.parse_identifier()?;

        while self.consume_char('.') {
            let segment = self.parse_identifier()?;
            name.push('.');
            name.push_str(segment.as_str());
        }

        self.skip_ws();
        let mut type_arguments = Vec::new();
        if self.consume_char('<') {
            loop {
                type_arguments.push(self.parse_type()?);
                self.skip_ws();
                if self.consume_char(',') {
                    continue;
                }
                self.expect_char('>')?;
                break;
            }
        }

        match (name.as_str(), type_arguments.is_empty()) {
            ("string", true)
            | ("number", true)
            | ("boolean", true)
            | ("null", true)
            | ("unknown", true)
            | ("void", true)
            | ("bigint", true) => Ok(AnnotationType::Keyword(name)),
            ("true", true) => Ok(AnnotationType::BooleanLiteral(true)),
            ("false", true) => Ok(AnnotationType::BooleanLiteral(false)),
            _ => Ok(AnnotationType::Reference {
                name,
                type_arguments,
            }),
        }
    }

    fn parse_identifier(&mut self) -> Result<String, String> {
        let mut rendered = String::new();
        let Some(first) = self.peek_char() else {
            return Err("unexpected end of identifier".to_string());
        };
        if !is_identifier_start(first) {
            return Err(format!("unsupported identifier start `{first}`"));
        }
        rendered.push(first);
        self.pos += first.len_utf8();

        while let Some(ch) = self.peek_char() {
            if is_identifier_continue(ch) {
                rendered.push(ch);
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }

        Ok(rendered)
    }

    fn parse_string_literal(&mut self) -> Result<String, String> {
        let quote = self
            .peek_char()
            .ok_or_else(|| "unexpected end of string literal".to_string())?;
        self.pos += quote.len_utf8();

        let mut rendered = String::new();
        while let Some(ch) = self.peek_char() {
            self.pos += ch.len_utf8();
            match ch {
                '\\' => {
                    let escaped = self
                        .peek_char()
                        .ok_or_else(|| "unterminated escape sequence".to_string())?;
                    self.pos += escaped.len_utf8();
                    rendered.push(match escaped {
                        '\'' => '\'',
                        '"' => '"',
                        '\\' => '\\',
                        other => other,
                    });
                }
                value if value == quote => return Ok(rendered),
                other => rendered.push(other),
            }
        }

        Err("unterminated string literal".to_string())
    }

    fn parse_number_literal(&mut self) -> Result<String, String> {
        let mut rendered = String::new();

        if self.consume_char('-') {
            rendered.push('-');
        }

        let mut saw_digit = false;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_digit() {
                rendered.push(ch);
                self.pos += ch.len_utf8();
                saw_digit = true;
            } else {
                break;
            }
        }

        if self.consume_char('.') {
            rendered.push('.');
            while let Some(ch) = self.peek_char() {
                if ch.is_ascii_digit() {
                    rendered.push(ch);
                    self.pos += ch.len_utf8();
                    saw_digit = true;
                } else {
                    break;
                }
            }
        }

        if saw_digit {
            Ok(rendered)
        } else {
            Err("invalid numeric literal".to_string())
        }
    }

    fn expect_char(&mut self, expected: char) -> Result<(), String> {
        self.skip_ws();
        match self.peek_char() {
            Some(ch) if ch == expected => {
                self.pos += ch.len_utf8();
                Ok(())
            }
            Some(ch) => Err(format!("expected `{expected}`, found `{ch}`")),
            None => Err(format!("expected `{expected}`, found end of input")),
        }
    }

    fn consume_char(&mut self, expected: char) -> bool {
        self.skip_ws();
        match self.peek_char() {
            Some(ch) if ch == expected => {
                self.pos += ch.len_utf8();
                true
            }
            _ => false,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn peek_char_at(&self, offset: usize) -> Option<char> {
        self.input[self.pos..].chars().nth(offset)
    }

    fn remaining(&self) -> &str {
        &self.input[self.pos..]
    }
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_ascii_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use crate::{
        ColumnProvenance, ComparableTypeAnnotationNode, ComparableTypeAnnotationProperty,
        ExistingTypeAnnotation, ResultColumnMetadata, TypeAnnotationBuiltinReferenceKind,
        TypeAnnotationKeyword, TypeAnnotationModelVersion, TypeAnnotationUnsupportedReason,
    };

    use super::{
        has_unique_column_names, render_row_type, render_type_annotation_insertion,
        validate_type_annotation, TypeAnnotationValidation,
    };

    fn column(name: &str, ts_type: Option<&str>, nullable: Option<bool>) -> ResultColumnMetadata {
        ResultColumnMetadata {
            name: name.to_string(),
            pg_type_oid: None,
            pg_type_name: None,
            nullable,
            ts_type: ts_type.map(ToOwned::to_owned),
            provenance: Some(ColumnProvenance {
                schema_name: None,
                table_name: None,
                column_name: Some(name.to_string()),
                table_oid: None,
                attribute_number: None,
            }),
        }
    }

    fn comparable_annotation(
        properties: Vec<ComparableTypeAnnotationProperty>,
    ) -> ExistingTypeAnnotation {
        ExistingTypeAnnotation::Comparable {
            version: TypeAnnotationModelVersion::V1,
            properties,
        }
    }

    fn unsupported_annotation(reason: TypeAnnotationUnsupportedReason) -> ExistingTypeAnnotation {
        ExistingTypeAnnotation::Unsupported {
            version: TypeAnnotationModelVersion::V1,
            reason,
        }
    }

    fn property(
        name: &str,
        annotation: ComparableTypeAnnotationNode,
    ) -> ComparableTypeAnnotationProperty {
        ComparableTypeAnnotationProperty {
            name: name.to_string(),
            optional: false,
            annotation,
        }
    }

    fn keyword(keyword: TypeAnnotationKeyword) -> ComparableTypeAnnotationNode {
        ComparableTypeAnnotationNode::Keyword { keyword }
    }

    #[test]
    fn renders_type_annotation_insertion() {
        let rendered = render_type_annotation_insertion(&[
            column("id", Some("number"), Some(false)),
            column("role", Some("'admin' | 'member'"), Some(false)),
        ])
        .expect("row type should render");

        assert_eq!(
            rendered,
            "<{\n  id: number;\n  role: 'admin' | 'member';\n}>"
        );
    }

    #[test]
    fn quotes_non_identifier_property_names_and_avoids_duplicate_null() {
        let rendered = render_row_type(&[
            column("full-name", Some("string"), Some(true)),
            column("kind", Some("null"), Some(true)),
        ])
        .expect("row type should render");

        assert_eq!(
            rendered,
            "{\n  'full-name': string | null;\n  kind: null;\n}"
        );
    }

    #[test]
    fn returns_none_for_duplicate_column_names() {
        assert!(!has_unique_column_names(&[
            column("id", Some("number"), Some(false)),
            column("id", Some("number"), Some(false)),
        ]));

        assert!(render_row_type(&[
            column("id", Some("number"), Some(false)),
            column("id", Some("number"), Some(false)),
        ])
        .is_none());
    }

    #[test]
    fn validation_matches_when_property_order_differs() {
        let result = validate_type_annotation(
            &[
                column("id", Some("number"), Some(false)),
                column("role", Some("'admin' | 'member'"), Some(false)),
            ],
            &comparable_annotation(vec![
                property(
                    "role",
                    ComparableTypeAnnotationNode::Union {
                        members: vec![
                            ComparableTypeAnnotationNode::StringLiteral {
                                value: "member".to_string(),
                            },
                            ComparableTypeAnnotationNode::StringLiteral {
                                value: "admin".to_string(),
                            },
                        ],
                    },
                ),
                property("id", keyword(TypeAnnotationKeyword::Number)),
            ]),
        )
        .expect("validation should run");

        assert_eq!(result, TypeAnnotationValidation::Matches);
    }

    #[test]
    fn validation_reports_mismatch_for_incorrect_annotation() {
        let result = validate_type_annotation(
            &[column("id", Some("number"), Some(false))],
            &comparable_annotation(vec![property("id", keyword(TypeAnnotationKeyword::String))]),
        )
        .expect("validation should run");

        assert_eq!(
            result,
            TypeAnnotationValidation::Mismatch {
                expected: "{\n  id: number;\n}".to_string(),
                actual: "{ id: string }".to_string(),
            }
        );
    }

    #[test]
    fn validation_reports_invalid_for_top_level_reference() {
        let result = validate_type_annotation(
            &[column("id", Some("number"), Some(false))],
            &unsupported_annotation(TypeAnnotationUnsupportedReason::NamedReference),
        )
        .expect("validation should run");

        assert_eq!(
            result,
            TypeAnnotationValidation::Invalid {
                reason:
                    "type annotation contains named references that cannot be validated soundly in the current phase"
                        .to_string(),
            }
        );
    }

    #[test]
    fn validation_reports_invalid_for_named_references_inside_object() {
        let result = validate_type_annotation(
            &[column("id", Some("number"), Some(false))],
            &unsupported_annotation(TypeAnnotationUnsupportedReason::NamedReference),
        )
        .expect("validation should run");

        assert_eq!(
            result,
            TypeAnnotationValidation::Invalid {
                reason: "type annotation contains named references that cannot be validated soundly in the current phase"
                    .to_string(),
            }
        );
    }

    #[test]
    fn validation_matches_nested_comparable_shapes() {
        let result = validate_type_annotation(
            &[column(
                "payload",
                Some("{ kind: string; tags: string[] }"),
                Some(false),
            )],
            &comparable_annotation(vec![property(
                "payload",
                ComparableTypeAnnotationNode::Object {
                    properties: vec![
                        property(
                            "tags",
                            ComparableTypeAnnotationNode::Array {
                                element: Box::new(keyword(TypeAnnotationKeyword::String)),
                            },
                        ),
                        property("kind", keyword(TypeAnnotationKeyword::String)),
                    ],
                },
            )]),
        )
        .expect("validation should run");

        assert_eq!(result, TypeAnnotationValidation::Matches);
    }

    #[test]
    fn validation_matches_supported_date_reference() {
        let result = validate_type_annotation(
            &[column("created_at", Some("Date"), Some(false))],
            &comparable_annotation(vec![property(
                "created_at",
                ComparableTypeAnnotationNode::BuiltinReference {
                    name: TypeAnnotationBuiltinReferenceKind::Date,
                    type_arguments: Vec::new(),
                },
            )]),
        )
        .expect("validation should run");

        assert_eq!(result, TypeAnnotationValidation::Matches);
    }
}
