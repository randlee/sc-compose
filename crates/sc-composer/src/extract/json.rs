//! Deterministic structural matching for known-template JSON.

use crate::messages::{
    JSON_PARSER_REJECTED, JSON_RENDERED_INPUT, JSON_TEMPLATE_CONTAINS, JSON_TEMPLATE_IS,
};
use std::cell::{Cell, RefCell};

use serde::{Deserialize, Serialize};

use crate::frontmatter::duplicates::CheckedValue;

use super::error::{DecodeFailure, JSON as ERRORS};
use super::{ComposeError, ExtractRequest, ExtractionReport, structural};

#[path = "json_limits.rs"]
mod limits;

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
) -> Result<JsonExtractionReport, ComposeError> {
    super::pipeline::extract(
        request,
        &super::pipeline::FormatSpec {
            format: structural::Format::Json,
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

fn parse_input(source: &str, template: bool) -> Result<serde_json::Value, ComposeError> {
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
    duplicate_key: Option<&str>,
) -> ComposeError {
    let message = error.to_string();
    if matches!(failure, Some(DecodeFailure::Duplicate)) {
        let context = duplicate_key.map_or_else(
            || "duplicate key in extracted input".to_owned(),
            |key| sc_error::fill(crate::messages::DUPLICATE_KEY_IN_EXTRACTED_INPUT, &[&key]),
        );
        ERRORS.duplicate.with_source(context, error)
    } else if template && source.contains("{{") {
        ERRORS.value.with_source(
            "JSON placeholders are only supported in string values",
            error,
        )
    } else if template {
        ERRORS
            .template
            .with_source(sc_error::fill(JSON_TEMPLATE_IS, &[&message]), error)
    } else {
        ERRORS
            .malformed
            .with_source(sc_error::fill(JSON_PARSER_REJECTED, &[&message]), error)
    }
}

fn parse_document(source: &str, template: bool) -> Result<serde_json::Value, ComposeError> {
    let mut deserializer = serde_json::Deserializer::from_str(source);
    let duplicate = Cell::new(false);
    let duplicate_key = RefCell::new(None);
    let CheckedValue(value) =
        CheckedValue::deserialize_checked(&mut deserializer, &duplicate, &duplicate_key).map_err(
            |error| {
                map_parse_error(
                    error,
                    duplicate.get().then_some(DecodeFailure::Duplicate),
                    template,
                    source,
                    duplicate_key.borrow().as_deref(),
                )
            },
        )?;
    deserializer.end().map_err(|error| {
        if template {
            ERRORS
                .template
                .with_source(sc_error::fill(JSON_TEMPLATE_CONTAINS, &[&error]), error)
        } else {
            ERRORS
                .malformed
                .with_source(sc_error::fill(JSON_RENDERED_INPUT, &[&error]), error)
        }
    })?;
    serde_json::to_value(value)
        .map_err(|error| map_parse_error(error, None, template, source, None))
}

#[cfg(test)]
mod typed_parse_tests {
    use super::*;

    #[test]
    fn duplicate_key_context_preserves_key_without_parsing_error_text() {
        let error = super::extract_json(&super::super::ExtractRequest::new(
            r#"{"part at line \"雪\"":"{{ value }}"}"#,
            r#"{"part at line \"雪\"":"first","part at line \"雪\"":"second"}"#,
            super::super::ExtractFormat::Json,
            &[],
            &[],
        ))
        .unwrap_err();
        assert_eq!(
            error.code(),
            Some(crate::codes::ERR_EXTRACT_JSON_DUPLICATE_KEY)
        );
        assert!(
            error.message().contains("part at line \"雪\""),
            "{}",
            error.message()
        );
        assert!(std::error::Error::source(&error).is_some());
    }

    #[test]
    fn json_custom_parse_error_category_does_not_depend_on_message() {
        use crate::ExtractionDiagnosticKind;
        for message in [
            "renamed parser failure",
            "duplicate JSON object key",
            "JSON nesting depth exceeds the maximum",
        ] {
            for (failure, code) in [
                (
                    Some(DecodeFailure::Duplicate),
                    crate::codes::ERR_EXTRACT_JSON_DUPLICATE_KEY,
                ),
                (None, crate::codes::ERR_EXTRACT_JSON_MALFORMED),
            ] {
                let source = <serde_json::Error as serde::de::Error>::custom(message);
                let error = map_parse_error(source, failure, false, "{}", None);
                assert_eq!(error.code(), Some(code));
                assert_eq!(
                    error.detail::<crate::ExtractionDiagnostic>().unwrap().kind,
                    ExtractionDiagnosticKind::Malformed
                );
            }
        }
    }
}
