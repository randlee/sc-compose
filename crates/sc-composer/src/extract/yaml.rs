//! Deterministic structural matching for known-template YAML.

use crate::messages::{
    DUPLICATE_YAML_MAPPING, YAML_NESTING_DEPTH, YAML_PARSER_REJECTED, YAML_TEMPLATE_IS,
};
use crate::yaml_events::{Policy, Resolved, Yaml};

use super::error::YAML as ERRORS;

#[path = "yaml_limits.rs"]
mod limits;
use super::{ComposeError, ExtractRequest, ExtractionReport, structural};

use super::pipeline::MAXIMUM_NESTING_DEPTH;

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

fn node(value: Yaml) -> Result<YamlNode, crate::yaml_events::YamlErrorKind> {
    Ok(match value {
        Yaml::Scalar(_, Resolved::Null, _) => YamlNode::Other(YamlScalar::Null),
        Yaml::Scalar(_, Resolved::Bool(value), _) => YamlNode::Other(YamlScalar::Bool(value)),
        Yaml::Scalar(_, Resolved::Int(value), _) => {
            YamlNode::Other(YamlScalar::Number(value.to_string()))
        }
        Yaml::Scalar(_, Resolved::Float(value), _) if !value.is_finite() => {
            YamlNode::Other(YamlScalar::Null)
        }
        Yaml::Scalar(_, Resolved::Float(value), _) => {
            YamlNode::Other(YamlScalar::Number(value.to_string()))
        }
        Yaml::Scalar(text, Resolved::Str, _) => YamlNode::String(text),
        Yaml::Seq(items, _) => {
            YamlNode::Sequence(items.into_iter().map(node).collect::<Result<_, _>>()?)
        }
        Yaml::Map(entries, _) => {
            let mut values = Vec::with_capacity(entries.len());
            for (key, value) in entries {
                let Yaml::Scalar(key, Resolved::Str, _) = key else {
                    return Err(crate::yaml_events::YamlErrorKind::NonStringKey);
                };
                values.push((key, node(value)?));
            }
            YamlNode::Mapping(values)
        }
        Yaml::Tagged(_, value, _) => return node(*value),
    })
}

pub(crate) fn extract_yaml(
    request: &ExtractRequest<'_>,
) -> Result<YamlExtractionReport, ComposeError> {
    super::pipeline::extract(
        request,
        &super::pipeline::FormatSpec {
            format: structural::Format::Yaml,
            validate_values: None,
        },
        parse_input,
        |value| structural::Node::yaml(value),
        |segment| match segment {
            structural::Segment::Key(key) => YamlPathSegment::MappingKey { key },
            structural::Segment::Index(index) => YamlPathSegment::SequenceIndex { index },
        },
        YamlExtractionSource::StringScalar,
    )
}

fn parse_input(source: &str, template: bool) -> Result<YamlNode, ComposeError> {
    limits::validate_parse_depth(source)?;
    if template {
        structural::Format::Yaml.reject_statements(source)?;
    }
    if contains_yaml_features(source) {
        return Err(alias_error(
            "YAML anchors, aliases, or tags are unsupported in extraction input",
        ));
    }
    match crate::yaml_events::parse(source, Policy::EXTRACT) {
        Ok(Some(value)) => node(value).map_err(|kind| {
            let message = crate::yaml_events::YamlError::new(kind, 1, 1, String::new()).to_string();
            ERRORS
                .malformed
                .error(sc_error::fill(YAML_PARSER_REJECTED, &[&message]))
        }),
        Ok(None) => Err(ERRORS
            .malformed
            .error("YAML input must contain one document")),
        Err(error) => Err(map_yaml_error(error, template)),
    }
}

fn map_yaml_error(error: crate::yaml_events::YamlError, template: bool) -> ComposeError {
    let message = error.to_string();
    match error.kind {
        crate::yaml_events::YamlErrorKind::TooDeep => ERRORS.input_limit.error(sc_error::fill(
            YAML_NESTING_DEPTH,
            &[&MAXIMUM_NESTING_DEPTH],
        )),
        crate::yaml_events::YamlErrorKind::DuplicateKey(key) => ERRORS
            .duplicate
            .error(sc_error::fill(DUPLICATE_YAML_MAPPING, &[&key])),
        crate::yaml_events::YamlErrorKind::MultipleDocuments => document_stream_error(),
        _ if template => ERRORS
            .template
            .error(sc_error::fill(YAML_TEMPLATE_IS, &[&message])),
        _ => ERRORS
            .malformed
            .error(sc_error::fill(YAML_PARSER_REJECTED, &[&message])),
    }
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

fn alias_error(message: impl Into<String>) -> ComposeError {
    super::error::YAML_ALIAS.error(message)
}

fn document_stream_error() -> ComposeError {
    super::error::YAML_STREAM
        .error("YAML document streams are unsupported; provide exactly one document")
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
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_EXTRACT_YAML_AMBIGUOUS })
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::WARN_EXTRACT_LOW_CONFIDENCE })
        );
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

        assert_eq!(error.code(), crate::codes::ERR_EXTRACT_AMBIGUOUS);
    }

    #[test]
    fn flow_style_anchor_alias_bypass_is_rejected() {
        let request = ExtractRequest::new("[1, 1]\n", "[&v 1,*v]\n", ExtractFormat::Yaml, &[], &[]);
        let error = extract_yaml(&request).unwrap_err();
        assert_eq!(
            error.code(),
            crate::codes::ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED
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
            crate::codes::ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED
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
            crate::codes::ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED
        );
    }
}
