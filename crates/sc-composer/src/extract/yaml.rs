//! Deterministic structural matching for known-template YAML.

use std::cell::Cell;

use std::collections::HashSet;
use std::fmt;

use serde::Deserialize;
use serde::de::{self, DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};

use crate::diagnostics::DiagnosticCode;
use crate::error::RecoveryHintKind;
use crate::frontmatter::parse_template_document;

use super::error::{DecodeFailure, YAML as ERRORS};

#[path = "yaml_limits.rs"]
mod limits;
use super::{ExtractError, ExtractRequest, ExtractionDiagnosticKind, ExtractionReport, structural};

pub(super) const MAX_YAML_INPUT_BYTES: usize = 1_048_576;
pub(super) const MAX_YAML_NESTING_DEPTH: usize = 64;
const MAX_YAML_OCCURRENCES: usize = 10_000;

/// YAML mapping-key or sequence-index path evidence.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum YamlPathSegment {
    /// A YAML mapping key.
    MappingKey {
        /// Mapping key.
        key: String,
    },
    /// A zero-based YAML sequence index.
    SequenceIndex {
        /// Sequence index.
        index: usize,
    },
}

/// YAML source evidence for a recovered string value.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum YamlExtractionSource {
    /// The scalar was recovered from a YAML string value.
    StringScalar,
}

/// YAML report alias over the generic extraction report.
pub type YamlExtractionReport = ExtractionReport<YamlPathSegment, YamlExtractionSource>;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum YamlNode {
    Mapping(Vec<(String, YamlNode)>),
    Sequence(Vec<YamlNode>),
    String(String),
    Other(YamlScalar),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum YamlScalar {
    Bool(bool),
    Number(String),
    Null,
}

struct YamlKey(String);

impl<'de> Deserialize<'de> for YamlKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct KeyVisitor;

        impl Visitor<'_> for KeyVisitor {
            type Value = YamlKey;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a YAML string mapping key")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(YamlKey(v.to_owned()))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(YamlKey(v))
            }
        }

        deserializer.deserialize_any(KeyVisitor)
    }
}

struct YamlNodeSeed<'a> {
    depth: usize,
    failure: &'a Cell<Option<DecodeFailure>>,
}

impl<'de> DeserializeSeed<'de> for YamlNodeSeed<'_> {
    type Value = YamlNode;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        if self.depth > MAX_YAML_NESTING_DEPTH {
            self.failure.set(Some(DecodeFailure::LegacyYamlDepth));
            return Err(D::Error::custom(format!(
                "YAML nesting depth exceeds the maximum of {MAX_YAML_NESTING_DEPTH}"
            )));
        }
        deserializer.deserialize_any(NodeVisitor {
            depth: self.depth,
            failure: self.failure,
        })
    }
}

struct NodeVisitor<'a> {
    depth: usize,
    failure: &'a Cell<Option<DecodeFailure>>,
}

impl<'de> Visitor<'de> for NodeVisitor<'_> {
    type Value = YamlNode;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML document value")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entries = Vec::new();
        let mut keys = HashSet::new();
        while let Some(YamlKey(key)) = map.next_key::<YamlKey>()? {
            if !keys.insert(key.clone()) {
                self.failure.set(Some(if self.depth == 0 {
                    DecodeFailure::Duplicate
                } else {
                    DecodeFailure::LegacyYamlNestedDuplicate
                }));
                return Err(de::Error::custom(format!(
                    "duplicate YAML mapping key: {key}"
                )));
            }
            entries.push((
                key,
                map.next_value_seed(YamlNodeSeed {
                    depth: self.depth + 1,
                    failure: self.failure,
                })?,
            ));
        }
        Ok(YamlNode::Mapping(entries))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element_seed(YamlNodeSeed {
            depth: self.depth + 1,
            failure: self.failure,
        })? {
            values.push(value);
        }
        Ok(YamlNode::Sequence(values))
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::String(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::String(v))
    }

    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::Other(YamlScalar::Bool(v)))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::Other(YamlScalar::Number(v.to_string())))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::Other(YamlScalar::Number(v.to_string())))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::Other(YamlScalar::Number(v.to_string())))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(YamlNode::Other(YamlScalar::Null))
    }
}

pub(crate) fn extract_yaml(
    request: &ExtractRequest<'_>,
) -> Result<YamlExtractionReport, ExtractError> {
    validate_input_size(request.template, "template")?;
    validate_input_size(request.rendered, "rendered YAML")?;
    let parsed_template = parse_template_document(request.template).map_err(|error| {
        ERRORS
            .template
            .error(format!("YAML template frontmatter is invalid: {error}"))
    })?;
    let template_source = parsed_template.body();
    limits::validate_parse_depth(template_source)?;
    structural::Format::Yaml.reject_statements(template_source)?;
    if contains_yaml_features(template_source) {
        return Err(alias_error(
            "YAML anchors, aliases, or tags are unsupported in known templates",
        ));
    }
    let template = parse_document(template_source, true)?;
    limits::validate_parse_depth(request.rendered)?;
    let rendered = parse_document(request.rendered, false)?;
    let matched = structural::match_document(
        &structural::Node::yaml(&template),
        &structural::Node::yaml(&rendered),
        structural::Format::Yaml,
        MAX_YAML_OCCURRENCES,
    )?;

    let (values, occurrences) = super::collect_captures(
        request,
        matched.captures.into_iter().map(|capture| {
            (
                capture.variable,
                capture
                    .path
                    .into_iter()
                    .map(|segment| match segment {
                        structural::Segment::Key(key) => YamlPathSegment::MappingKey { key },
                        structural::Segment::Index(index) => {
                            YamlPathSegment::SequenceIndex { index }
                        }
                    })
                    .collect(),
                YamlExtractionSource::StringScalar,
                capture.rendered_text,
            )
        }),
    );
    YamlExtractionReport::new_with_ambiguity_code(
        values,
        occurrences,
        1.0,
        Vec::new(),
        DiagnosticCode::ErrExtractYamlAmbiguous,
    )
}

fn validate_input_size(source: &str, label: &str) -> Result<(), ExtractError> {
    super::input_limits::validate_input_size(
        source,
        label,
        "YAML",
        MAX_YAML_INPUT_BYTES,
        |message| ERRORS.input_limit.error(message),
    )
}

fn map_parse_error(
    error: &serde_yaml::Error,
    failure: Option<DecodeFailure>,
    template: bool,
) -> ExtractError {
    let message = error.to_string();
    if matches!(failure, Some(DecodeFailure::Duplicate)) {
        ERRORS.duplicate.error(message)
    } else if template {
        // Nested YAML custom errors used this fallback because serde prefixed their path on develop.
        ERRORS.template.error(format!(
            "YAML template is not a supported known document: {message}"
        ))
    } else {
        ERRORS
            .malformed
            .error(format!("YAML parser rejected rendered input: {message}"))
    }
}

fn parse_document(source: &str, template: bool) -> Result<YamlNode, ExtractError> {
    if contains_yaml_features(source) {
        return Err(alias_error(
            "YAML anchors, aliases, or tags are unsupported in extraction input",
        ));
    }
    let mut documents = serde_yaml::Deserializer::from_str(source);
    let Some(document) = documents.next() else {
        return Err(ERRORS
            .malformed
            .error("YAML input must contain one document"));
    };
    let failure = Cell::new(None);
    let node = YamlNodeSeed {
        depth: 0,
        failure: &failure,
    }
    .deserialize(document)
    .map_err(|error| map_parse_error(&error, failure.get(), template))?;
    if documents.next().is_some() {
        return Err(document_stream_error());
    }
    Ok(node)
}

fn contains_yaml_features(source: &str) -> bool {
    let bytes = source.as_bytes();
    let mut quote = None;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        match quote {
            Some(b'"') => {
                if byte == b'\\' {
                    index += 2;
                } else {
                    if byte == b'"' {
                        quote = None;
                    }
                    index += 1;
                }
            }
            Some(b'\'') => {
                if byte == b'\'' && bytes.get(index + 1) == Some(&b'\'') {
                    index += 2;
                } else {
                    if byte == b'\'' {
                        quote = None;
                    }
                    index += 1;
                }
            }
            Some(_) => index += 1,
            None => {
                match byte {
                    b'"' | b'\'' => quote = Some(byte),
                    b'#' if is_yaml_comment_boundary(bytes, index) => {
                        while index < bytes.len() && bytes[index] != b'\n' {
                            index += 1;
                        }
                        continue;
                    }
                    b'&' | b'*' | b'!' if is_yaml_feature_boundary(bytes, index) => {
                        let is_named_feature = bytes.get(index + 1).is_some_and(|next| {
                            next.is_ascii_alphanumeric() || *next == b'_' || *next == b'-'
                        });
                        let is_tag = byte == b'!';
                        if is_named_feature || is_tag {
                            return true;
                        }
                    }
                    _ => {}
                }
                index += 1;
            }
        }
    }
    false
}

fn is_yaml_feature_boundary(bytes: &[u8], index: usize) -> bool {
    index == 0
        || bytes[index - 1].is_ascii_whitespace()
        || matches!(
            bytes[index - 1],
            b'[' | b']' | b'{' | b'}' | b',' | b':' | b'?' | b'-'
        )
}

fn is_yaml_comment_boundary(bytes: &[u8], index: usize) -> bool {
    index == 0 || bytes[index - 1].is_ascii_whitespace()
}

fn alias_error(message: impl Into<String>) -> ExtractError {
    ExtractError::format_error(
        DiagnosticCode::ErrExtractYamlAliasUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        message,
        RecoveryHintKind::UnsupportedConstruct {
            description: "expand YAML anchors and aliases into explicit content".to_owned(),
        },
    )
}

fn document_stream_error() -> ExtractError {
    ExtractError::format_error(
        DiagnosticCode::ErrExtractYamlDocumentStream,
        ExtractionDiagnosticKind::Unsupported,
        "YAML document streams are unsupported; provide exactly one document",
        RecoveryHintKind::InspectInput {
            description: "remove additional YAML documents from the rendered input".to_owned(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::extract_yaml;
    use crate::extract::{ExtractFormat, ExtractRequest};
    use crate::types::VariableName;

    #[test]
    fn reports_occurrence_ambiguity_for_repeated_variable_paths() {
        let request = ExtractRequest::new(
            "first: \"{{ value }}\"\nsecond: \"{{ value }}\"\n",
            "first: Ada\nsecond: Ada\n",
            ExtractFormat::Yaml,
            &[],
            &[],
        );
        let report = extract_yaml(&request).unwrap();

        assert!(report.values.is_empty());
        assert_eq!(report.occurrences.len(), 2);
        assert!(
            report
                .occurrences
                .iter()
                .all(|occurrence| { occurrence.variable == VariableName::new("value").unwrap() })
        );
        assert_eq!(report.diagnostics.len(), 2);
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == crate::diagnostics::DiagnosticCode::ErrExtractYamlAmbiguous
        }));
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == crate::diagnostics::DiagnosticCode::WarnExtractLowConfidence
        }));
    }

    #[test]
    fn rejects_adjacent_variable_expressions_as_ambiguous() {
        let request = ExtractRequest::new(
            "value: \"{{ first }}{{ second }}\"\n",
            "value: AB\n",
            ExtractFormat::Yaml,
            &[],
            &[],
        );

        let error = extract_yaml(&request).unwrap_err();

        assert_eq!(
            error.code(),
            crate::diagnostics::DiagnosticCode::ErrExtractYamlAmbiguous
        );
    }

    #[test]
    fn flow_style_anchor_alias_bypass_is_rejected() {
        let request = ExtractRequest::new("[1, 1]\n", "[&v 1,*v]\n", ExtractFormat::Yaml, &[], &[]);
        let error = extract_yaml(&request).unwrap_err();
        assert_eq!(
            error.code(),
            crate::diagnostics::DiagnosticCode::ErrExtractYamlAliasUnsupported
        );
    }

    #[test]
    fn nested_flow_anchor_alias_bypass_is_rejected() {
        let request = ExtractRequest::new(
            "{x: \"{{ x }}\", y: [1, 1]}\n",
            "{x: \"Ada\", y: [1,&v 1]}\n",
            ExtractFormat::Yaml,
            &[],
            &[],
        );
        let error = extract_yaml(&request).unwrap_err();
        assert_eq!(
            error.code(),
            crate::diagnostics::DiagnosticCode::ErrExtractYamlAliasUnsupported
        );
    }

    #[test]
    fn escaped_double_quote_does_not_desync_alias_detection() {
        let request = ExtractRequest::new(
            "name: \"{{ name }}\"\nalias: 1\ncopy: 1\n",
            "name: \"a\\\"b\"\nalias: &v 1\ncopy: *v\n",
            ExtractFormat::Yaml,
            &[],
            &[],
        );
        let error = extract_yaml(&request).unwrap_err();
        assert_eq!(
            error.code(),
            crate::diagnostics::DiagnosticCode::ErrExtractYamlAliasUnsupported
        );
    }
}

#[cfg(test)]
mod typed_parse_tests {
    use super::*;

    #[test]
    fn yaml_custom_parse_error_category_does_not_depend_on_message() {
        use crate::{DiagnosticCode, ExtractionDiagnosticKind};
        for message in [
            "renamed parser failure",
            "duplicate YAML object key",
            "YAML nesting depth exceeds the maximum",
        ] {
            for (failure, code) in [
                (
                    Some(DecodeFailure::LegacyYamlDepth),
                    DiagnosticCode::ErrExtractYamlMalformed,
                ),
                (
                    Some(DecodeFailure::LegacyYamlNestedDuplicate),
                    DiagnosticCode::ErrExtractYamlMalformed,
                ),
                (
                    Some(DecodeFailure::Duplicate),
                    DiagnosticCode::ErrExtractYamlDuplicateKey,
                ),
                (None, DiagnosticCode::ErrExtractYamlMalformed),
            ] {
                let source = <serde_yaml::Error as serde::de::Error>::custom(message);
                let error = map_parse_error(&source, failure, false);
                assert_eq!(error.code(), code);
                assert_eq!(
                    error.diagnostic().unwrap().kind,
                    ExtractionDiagnosticKind::Malformed
                );
            }
        }
    }
}
