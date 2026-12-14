//! Deterministic structural matching for known-template JSON.

use std::cell::Cell;

use serde::{Deserialize, Serialize};

use crate::frontmatter::duplicates::CheckedValue;

use super::error::{DecodeFailure, JSON as ERRORS};
use super::{ExtractError, ExtractRequest, ExtractionReport, structural};

#[path = "json_limits.rs"]
mod limits;

pub(super) const MAX_JSON_NESTING_DEPTH: usize = 64;

/// JSON object-key or array-index path evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JsonPathSegment {
    /// A JSON object key.
    ObjectKey {
        /// Object key.
        key: String,
    },
    /// A zero-based JSON array index.
    ArrayIndex {
        /// Array index.
        index: usize,
    },
}

/// JSON source evidence for a recovered string value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JsonExtractionSource {
    /// The scalar was recovered from a JSON string value.
    StringValue,
}

/// JSON report alias over the generic extraction report.
pub type JsonExtractionReport = ExtractionReport<JsonPathSegment, JsonExtractionSource>;

pub(crate) fn extract_json(
    request: &ExtractRequest<'_>,
) -> Result<JsonExtractionReport, ExtractError> {
    super::pipeline::extract(
        request,
        &super::pipeline::FormatSpec {
            format: structural::Format::Json,
            empty_confidence: 0.0,
            validate_values: None,
        },
        parse_input,
        |value| structural::Node::json(value),
        |segment| match segment {
            structural::Segment::Key(key) => JsonPathSegment::ObjectKey { key },
            structural::Segment::Index(index) => JsonPathSegment::ArrayIndex { index },
        },
        JsonExtractionSource::StringValue,
    )
}

fn parse_input(source: &str, template: bool) -> Result<serde_json::Value, ExtractError> {
    limits::validate_parse_depth(source)?;
    if template {
        structural::Format::Json.reject_statements(source)?;
    }
    parse_document(source, template)
}

fn map_parse_error(
    error: serde_json::Error,
    failure: Option<DecodeFailure>,
    template: bool,
    source: &str,
) -> ExtractError {
    let message = error.to_string();
    if matches!(failure, Some(DecodeFailure::Duplicate)) {
        ERRORS.duplicate.with_source(message, error)
    } else if template && source.contains("{{") {
        ERRORS.value.with_source(
            "JSON placeholders are only supported in string values",
            error,
        )
    } else if template {
        ERRORS.template.with_source(
            format!("JSON template is not a supported known document: {message}"),
            error,
        )
    } else {
        ERRORS.malformed.with_source(
            format!("JSON parser rejected rendered input: {message}"),
            error,
        )
    }
}

fn parse_document(source: &str, template: bool) -> Result<serde_json::Value, ExtractError> {
    let mut deserializer = serde_json::Deserializer::from_str(source);
    let duplicate = Cell::new(false);
    let CheckedValue(value) = CheckedValue::deserialize_checked(&mut deserializer, &duplicate)
        .map_err(|error| {
            map_parse_error(
                error,
                duplicate.get().then_some(DecodeFailure::Duplicate),
                template,
                source,
            )
        })?;
    deserializer.end().map_err(|error| {
        if template {
            ERRORS.template.with_source(
                format!("JSON template contains trailing input: {error}"),
                error,
            )
        } else {
            ERRORS.malformed.with_source(
                format!("JSON rendered input contains trailing input: {error}"),
                error,
            )
        }
    })?;
    serde_json::to_value(value).map_err(|error| map_parse_error(error, None, template, source))
}

#[cfg(test)]
mod typed_parse_tests {
    use super::*;

    #[test]
    fn json_custom_parse_error_category_does_not_depend_on_message() {
        use crate::{DiagnosticCode, ExtractionDiagnosticKind};
        for message in [
            "renamed parser failure",
            "duplicate JSON object key",
            "JSON nesting depth exceeds the maximum",
        ] {
            for (failure, code) in [
                (
                    Some(DecodeFailure::Duplicate),
                    DiagnosticCode::ErrExtractJsonDuplicateKey,
                ),
                (None, DiagnosticCode::ErrExtractJsonMalformed),
            ] {
                let source = <serde_json::Error as serde::de::Error>::custom(message);
                let error = map_parse_error(source, failure, false, "{}");
                assert_eq!(error.code(), code);
                assert_eq!(
                    error.diagnostic().unwrap().kind,
                    ExtractionDiagnosticKind::Malformed
                );
            }
        }
    }
}
