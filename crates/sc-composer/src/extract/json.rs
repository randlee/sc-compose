//! Deterministic structural matching for known-template JSON.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::de::{self, DeserializeSeed, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};

use crate::diagnostics::DiagnosticCode;
use crate::frontmatter::parse_template_document;
use crate::types::VariableName;

use super::error::JSON as ERRORS;
use super::{ExtractError, ExtractRequest, ExtractionOccurrence, ExtractionReport, raw_text};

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

#[derive(Clone, Debug)]
struct Capture {
    variable: VariableName,
    path: Vec<JsonPathSegment>,
    rendered_text: String,
}

#[derive(Default)]
struct Evidence {
    compared_values: usize,
}

pub(crate) fn extract_json(
    request: &ExtractRequest<'_>,
) -> Result<JsonExtractionReport, ExtractError> {
    limits::validate_input_size(request.template, "template")?;
    limits::validate_input_size(request.rendered, "rendered JSON")?;
    let parsed_template = parse_template_document(request.template).map_err(|error| {
        ERRORS
            .template
            .error(format!("JSON template frontmatter is invalid: {error}"))
    })?;
    let template_source = parsed_template.body();
    limits::validate_parse_depth(template_source)?;
    if template_source.contains("{%") || template_source.contains("{#") {
        return Err(ERRORS
            .template
            .error("JSON extraction does not support Jinja statements or comments"));
    }
    let template = parse_document(template_source, true)?;
    limits::validate_parse_depth(request.rendered)?;
    let rendered = parse_document(request.rendered, false)?;
    limits::validate_value_limits(&template, 0)?;
    limits::validate_value_limits(&rendered, 0)?;
    let mut captures = Vec::new();
    let mut evidence = Evidence::default();
    match_json(&template, &rendered, &[], &mut captures, &mut evidence)?;

    let selected = captures
        .into_iter()
        .filter(|capture| selected_variable(&capture.variable, request))
        .collect::<Vec<_>>();
    let mut values = BTreeMap::new();
    let mut occurrences = Vec::new();
    for capture in selected {
        values
            .entry(capture.variable.clone())
            .or_insert_with(|| capture.rendered_text.clone());
        occurrences.push(ExtractionOccurrence {
            variable: capture.variable,
            path: capture.path,
            source: JsonExtractionSource::StringValue,
            rendered_text: Some(capture.rendered_text),
        });
    }
    let confidence = if evidence.compared_values == 0 {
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

fn selected_variable(variable: &VariableName, request: &ExtractRequest<'_>) -> bool {
    (request.include.is_empty() || request.include.contains(variable))
        && !request.exclude.contains(variable)
}

fn match_json(
    template: &serde_json::Value,
    rendered: &serde_json::Value,
    path: &[JsonPathSegment],
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ExtractError> {
    match (template, rendered) {
        (serde_json::Value::Object(template), serde_json::Value::Object(rendered)) => {
            for (key, template_value) in template {
                reject_dynamic_key(key, path)?;
                let rendered_value = rendered
                    .get(key)
                    .ok_or_else(|| ERRORS.missing_path(&format_path(path), key))?;
                let child_path = path
                    .iter()
                    .cloned()
                    .chain([JsonPathSegment::ObjectKey { key: key.clone() }])
                    .collect::<Vec<_>>();
                match_json(
                    template_value,
                    rendered_value,
                    &child_path,
                    captures,
                    evidence,
                )?;
            }
            if rendered.keys().any(|key| !template.contains_key(key)) {
                return Err(ERRORS.shape(
                    &format_path(path),
                    "JSON object keys do not match the known template",
                ));
            }
        }
        (serde_json::Value::Array(template), serde_json::Value::Array(rendered)) => {
            validate_array_length(template.len(), rendered.len(), path)?;
            for (index, (template_value, rendered_value)) in
                template.iter().zip(rendered).enumerate()
            {
                let child_path = path
                    .iter()
                    .cloned()
                    .chain([JsonPathSegment::ArrayIndex { index }])
                    .collect::<Vec<_>>();
                match_json(
                    template_value,
                    rendered_value,
                    &child_path,
                    captures,
                    evidence,
                )?;
            }
        }
        (serde_json::Value::String(template), serde_json::Value::String(rendered)) => {
            match_json_string(template, rendered, path, captures, evidence)?;
        }
        (serde_json::Value::String(_), _) => {
            return Err(ERRORS.shape(&format_path(path), "JSON string value changed type"));
        }
        (template, rendered) if template == rendered => {
            evidence.compared_values += 1;
        }
        (serde_json::Value::Null, _) => {
            return Err(ERRORS.shape(
                &format_path(path),
                "JSON null value does not match the known template",
            ));
        }
        (_, _) => {
            return Err(ERRORS.shape(
                &format_path(path),
                "JSON value does not match the known template",
            ));
        }
    }
    Ok(())
}

fn validate_array_length(
    template: usize,
    rendered: usize,
    path: &[JsonPathSegment],
) -> Result<(), ExtractError> {
    if template != rendered {
        return Err(ERRORS.shape(
            &format_path(path),
            "JSON array length does not match the known template",
        ));
    }
    Ok(())
}

fn match_json_string(
    template: &str,
    rendered: &str,
    path: &[JsonPathSegment],
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ExtractError> {
    let segments = raw_text::parse_raw_text_segments(template)
        .map_err(|error| ERRORS.map_raw_text(error, &format_path(path)))?;
    let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
        segments: &segments,
        rendered_candidate: rendered,
    })
    .map_err(|error| ERRORS.map_raw_text(error, &format_path(path)))?;
    evidence.compared_values += 1;
    if let Some(ambiguity) = matched.ambiguity {
        return Err(ERRORS.ambiguity.error(raw_text::format_diagnostic_message(
            &ambiguity.message,
            ambiguity.span,
        )));
    }
    for capture in matched.captures {
        if captures.len() >= MAX_JSON_OCCURRENCES {
            return Err(ERRORS.input_limit.error(format!(
                "JSON extraction exceeded the maximum of {MAX_JSON_OCCURRENCES} occurrences"
            )));
        }
        debug_assert_eq!(&rendered[capture.span.clone()], capture.rendered_text);
        captures.push(Capture {
            variable: capture.variable,
            path: path.to_owned(),
            rendered_text: capture.rendered_text,
        });
    }
    Ok(())
}

fn reject_dynamic_key(key: &str, path: &[JsonPathSegment]) -> Result<(), ExtractError> {
    let segments = raw_text::parse_raw_text_segments(key)
        .map_err(|error| ERRORS.map_raw_text(error, &format_path(path)))?;
    if segments
        .iter()
        .any(|segment| matches!(segment, raw_text::RawTextSegment::Variable(_)))
    {
        return Err(ERRORS.value.error(
            "JSON object keys must be static strings; placeholders in keys are unsupported",
        ));
    }
    Ok(())
}

fn parse_document(source: &str, template: bool) -> Result<serde_json::Value, ExtractError> {
    let mut deserializer = serde_json::Deserializer::from_str(source);
    let value = StrictJsonValue::deserialize(&mut deserializer).map_err(|error| {
        let message = error.to_string();
        if message.starts_with("JSON nesting depth exceeds the maximum") {
            ERRORS.input_limit.error(message)
        } else if message.starts_with("duplicate JSON object key") {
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
    Ok(value.0)
}

fn format_path(path: &[JsonPathSegment]) -> String {
    let mut result = String::from("$");
    for segment in path {
        match segment {
            JsonPathSegment::ObjectKey { key } => {
                let _ = write!(result, ".{key}");
            }
            JsonPathSegment::ArrayIndex { index } => {
                let _ = write!(result, "[{index}]");
            }
        }
    }
    result
}

#[derive(Clone, Debug)]
struct StrictJsonValue(serde_json::Value);

impl<'de> Deserialize<'de> for StrictJsonValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::deserialize_at(deserializer, 0)
    }
}

struct StrictJsonSeed {
    depth: usize,
}

impl<'de> DeserializeSeed<'de> for StrictJsonSeed {
    type Value = StrictJsonValue;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        StrictJsonValue::deserialize_at(deserializer, self.depth)
    }
}

struct StrictVisitor {
    depth: usize,
}

impl<'de> Visitor<'de> for StrictVisitor {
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
        if self.depth > MAX_JSON_NESTING_DEPTH {
            return Err(de::Error::custom(format!(
                "JSON nesting depth exceeds the maximum of {MAX_JSON_NESTING_DEPTH}"
            )));
        }
        let mut values = Vec::new();
        while let Some(value) = seq.next_element_seed(StrictJsonSeed {
            depth: self.depth + 1,
        })? {
            values.push(value.0);
        }
        Ok(StrictJsonValue(serde_json::Value::Array(values)))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        if self.depth > MAX_JSON_NESTING_DEPTH {
            return Err(de::Error::custom(format!(
                "JSON nesting depth exceeds the maximum of {MAX_JSON_NESTING_DEPTH}"
            )));
        }
        let mut values = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(de::Error::custom(format!(
                    "duplicate JSON object key: {key}"
                )));
            }
            let value = map.next_value_seed(StrictJsonSeed {
                depth: self.depth + 1,
            })?;
            values.insert(key, value.0);
        }
        Ok(StrictJsonValue(serde_json::Value::Object(values)))
    }
}

impl StrictJsonValue {
    fn deserialize_at<'de, D>(deserializer: D, depth: usize) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        if depth > MAX_JSON_NESTING_DEPTH {
            return Err(D::Error::custom(format!(
                "JSON nesting depth exceeds the maximum of {MAX_JSON_NESTING_DEPTH}"
            )));
        }
        deserializer.deserialize_any(StrictVisitor { depth })
    }
}
