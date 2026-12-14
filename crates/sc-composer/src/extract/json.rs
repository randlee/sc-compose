//! Deterministic structural matching for known-template JSON.

use std::cell::Cell;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};

use crate::diagnostics::DiagnosticCode;
use crate::frontmatter::parse_template_document;

use super::error::{DecodeFailure, JSON as ERRORS};
use super::{ExtractError, ExtractRequest, ExtractionReport, structural};

#[path = "json_limits.rs"]
mod limits;

pub(super) const MAX_JSON_INPUT_BYTES: usize = 1_048_576;
pub(super) const MAX_JSON_NESTING_DEPTH: usize = 64;
const MAX_JSON_OCCURRENCES: usize = 10_000;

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
    validate_input_size(request.template, "template")?;
    validate_input_size(request.rendered, "rendered JSON")?;
    let parsed_template = parse_template_document(request.template).map_err(|error| {
        ERRORS
            .template
            .error(format!("JSON template frontmatter is invalid: {error}"))
    })?;
    let template_source = parsed_template.body();
    limits::validate_parse_depth(template_source)?;
    structural::Format::Json.reject_statements(template_source)?;
    let template = parse_document(template_source, true)?;
    limits::validate_parse_depth(request.rendered)?;
    let rendered = parse_document(request.rendered, false)?;
    let matched = structural::match_document(
        &structural::Node::json(&template),
        &structural::Node::json(&rendered),
        structural::Format::Json,
        MAX_JSON_OCCURRENCES,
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
                        structural::Segment::Key(key) => JsonPathSegment::ObjectKey { key },
                        structural::Segment::Index(index) => JsonPathSegment::ArrayIndex { index },
                    })
                    .collect(),
                JsonExtractionSource::StringValue,
                capture.rendered_text,
            )
        }),
    );
    let confidence = if matched.compared_values == 0 {
        0.0
    } else {
        1.0
    };
    JsonExtractionReport::new_with_ambiguity_code(
        values,
        occurrences,
        confidence,
        Vec::new(),
        DiagnosticCode::ErrExtractJsonAmbiguous,
    )
}

fn validate_input_size(source: &str, label: &str) -> Result<(), ExtractError> {
    super::input_limits::validate_input_size(
        source,
        label,
        "JSON",
        MAX_JSON_INPUT_BYTES,
        |message| ERRORS.input_limit.error(message),
    )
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
    let failure = Cell::new(None);
    let value = StrictJsonSeed { failure: &failure }
        .deserialize(&mut deserializer)
        .map_err(|error| map_parse_error(error, failure.get(), template, source))?;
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
    Ok(value.0)
}

#[derive(Clone, Debug)]
struct StrictJsonValue(serde_json::Value);

struct StrictJsonSeed<'a> {
    failure: &'a Cell<Option<DecodeFailure>>,
}

impl<'de> DeserializeSeed<'de> for StrictJsonSeed<'_> {
    type Value = StrictJsonValue;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(StrictVisitor {
            failure: self.failure,
        })
    }
}

struct StrictVisitor<'a> {
    failure: &'a Cell<Option<DecodeFailure>>,
}

impl<'de> Visitor<'de> for StrictVisitor<'_> {
    type Value = StrictJsonValue;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("one JSON value without duplicate object keys")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::Bool(v)))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::Number(v.into())))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::Number(v.into())))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        let number = serde_json::Number::from_f64(v)
            .ok_or_else(|| E::custom("JSON number is not finite"))?;
        Ok(StrictJsonValue(serde_json::Value::Number(number)))
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::String(v.to_owned())))
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::String(v)))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(StrictJsonValue(serde_json::Value::Null))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element_seed(StrictJsonSeed {
            failure: self.failure,
        })? {
            values.push(value.0);
        }
        Ok(StrictJsonValue(serde_json::Value::Array(values)))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut values = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                self.failure.set(Some(DecodeFailure::Duplicate));
                return Err(de::Error::custom(format!(
                    "duplicate JSON object key: {key}"
                )));
            }
            let value = map.next_value_seed(StrictJsonSeed {
                failure: self.failure,
            })?;
            values.insert(key, value.0);
        }
        Ok(StrictJsonValue(serde_json::Value::Object(values)))
    }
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
