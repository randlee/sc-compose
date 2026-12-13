//! Deterministic structural matching for known-template TOML.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::diagnostics::DiagnosticCode;
use crate::frontmatter::parse_template_document;
use crate::types::VariableName;

use super::error::TOML as ERRORS;
use super::{ExtractError, ExtractRequest, ExtractionOccurrence, ExtractionReport, raw_text};

const MAX_TOML_INPUT_BYTES: usize = 1_048_576;
const MAX_TOML_NESTING_DEPTH: usize = 64;
const MAX_TOML_OCCURRENCES: usize = 10_000;

/// TOML table-key or array-index path evidence.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TomlPathSegment {
    /// A TOML table or value key.
    TableKey {
        /// Table or value key.
        key: String,
    },
    /// A zero-based TOML array or array-of-table index.
    ArrayIndex {
        /// Array index.
        index: usize,
    },
}

/// TOML source evidence for a recovered string value.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TomlExtractionSource {
    /// The scalar was recovered from a TOML string value.
    StringValue,
}

/// TOML report alias over the generic extraction report.
pub type TomlExtractionReport = ExtractionReport<TomlPathSegment, TomlExtractionSource>;

#[derive(Clone, Debug)]
struct Capture {
    variable: VariableName,
    path: Vec<TomlPathSegment>,
    rendered_text: String,
}

pub(crate) fn extract_toml(
    request: &ExtractRequest<'_>,
) -> Result<TomlExtractionReport, ExtractError> {
    validate_input_size(request.template, "template")?;
    validate_input_size(request.rendered, "rendered TOML")?;
    let parsed_template = parse_template_document(request.template).map_err(|error| {
        ERRORS
            .template
            .error(format!("TOML template frontmatter is invalid: {error}"))
    })?;
    let template_source = parsed_template.body();
    validate_parse_depth(template_source)?;
    if template_source.contains("{%") || template_source.contains("{#") {
        return Err(ERRORS
            .template
            .error("TOML extraction does not support Jinja statements or comments"));
    }
    let template = parse_document(template_source, true)?;
    validate_parse_depth(request.rendered)?;
    let rendered = parse_document(request.rendered, false)?;
    validate_value_limits(&template, 0)?;
    validate_value_limits(&rendered, 0)?;
    let mut captures = Vec::new();
    match_toml(&template, &rendered, &[], &mut captures)?;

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
            source: TomlExtractionSource::StringValue,
            rendered_text: Some(capture.rendered_text),
        });
    }
    TomlExtractionReport::new_with_ambiguity_code(
        values,
        occurrences,
        1.0,
        Vec::new(),
        DiagnosticCode::ErrExtractTomlAmbiguous,
    )
}

fn selected_variable(variable: &VariableName, request: &ExtractRequest<'_>) -> bool {
    (request.include.is_empty() || request.include.contains(variable))
        && !request.exclude.contains(variable)
}

fn match_toml(
    template: &toml::Value,
    rendered: &toml::Value,
    path: &[TomlPathSegment],
    captures: &mut Vec<Capture>,
) -> Result<(), ExtractError> {
    match (template, rendered) {
        (toml::Value::Table(template), toml::Value::Table(rendered)) => {
            for (key, template_value) in template {
                reject_dynamic_key(key, path)?;
                let rendered_value = rendered
                    .get(key)
                    .ok_or_else(|| ERRORS.missing_path(&format_path(path), key))?;
                let child_path = path
                    .iter()
                    .cloned()
                    .chain([TomlPathSegment::TableKey { key: key.clone() }])
                    .collect::<Vec<_>>();
                match_toml(template_value, rendered_value, &child_path, captures)?;
            }
            if rendered.keys().any(|key| !template.contains_key(key)) {
                return Err(ERRORS.shape(
                    &format_path(path),
                    "TOML table keys do not match the known template",
                ));
            }
        }
        (toml::Value::Array(template), toml::Value::Array(rendered)) => {
            match_toml_array(template, rendered, path, captures)?;
        }
        (toml::Value::String(template), toml::Value::String(rendered)) => {
            let segments = raw_text::parse_raw_text_segments(template)
                .map_err(|error| ERRORS.map_raw_text(error, &format_path(path)))?;
            let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
                segments: &segments,
                rendered_candidate: rendered,
            })
            .map_err(|error| ERRORS.map_raw_text(error, &format_path(path)))?;
            if let Some(ambiguity) = matched.ambiguity {
                return Err(ERRORS.ambiguity.error(raw_text::format_diagnostic_message(
                    &ambiguity.message,
                    ambiguity.span,
                )));
            }
            for capture in matched.captures {
                if captures.len() >= MAX_TOML_OCCURRENCES {
                    return Err(ERRORS.input_limit.error(format!(
                        "TOML extraction exceeded the maximum of {MAX_TOML_OCCURRENCES} occurrences"
                    )));
                }
                captures.push(Capture {
                    variable: capture.variable,
                    path: path.to_owned(),
                    rendered_text: capture.rendered_text,
                });
            }
        }
        (toml::Value::String(_), _) => {
            return Err(ERRORS.shape(&format_path(path), "TOML string value changed type"));
        }
        (template, rendered) if template == rendered => {}
        (_, _) => {
            return Err(ERRORS.shape(
                &format_path(path),
                "TOML value does not match the known template",
            ));
        }
    }
    Ok(())
}

/// Match a fixed-shape TOML array, including an array-of-tables produced by
/// repeated `[[table]]` declarations.
///
/// TOML array cardinality is part of the known-template contract: the
/// rendered document must contain exactly as many elements as the template.
/// Each element is then matched recursively so table keys, scalar values, and
/// nested arrays retain the same structural checks and occurrence paths.
fn match_toml_array(
    template: &[toml::Value],
    rendered: &[toml::Value],
    path: &[TomlPathSegment],
    captures: &mut Vec<Capture>,
) -> Result<(), ExtractError> {
    if template.len() != rendered.len() {
        let is_array_of_tables = template
            .iter()
            .chain(rendered)
            .all(|value| matches!(value, toml::Value::Table(_)));
        let message = if is_array_of_tables {
            "TOML array-of-tables length does not match the known template"
        } else {
            "TOML array length does not match the known template"
        };
        return Err(ERRORS.shape(&format_path(path), message));
    }

    for (index, (template_value, rendered_value)) in template.iter().zip(rendered).enumerate() {
        let child_path = path
            .iter()
            .cloned()
            .chain([TomlPathSegment::ArrayIndex { index }])
            .collect::<Vec<_>>();
        match_toml(template_value, rendered_value, &child_path, captures)?;
    }
    Ok(())
}

fn validate_input_size(source: &str, label: &str) -> Result<(), ExtractError> {
    if source.len() > MAX_TOML_INPUT_BYTES {
        return Err(ERRORS.input_limit.error(format!(
            "TOML {label} input is {} bytes; maximum is {MAX_TOML_INPUT_BYTES} bytes",
            source.len()
        )));
    }
    Ok(())
}

fn validate_value_limits(value: &toml::Value, depth: usize) -> Result<(), ExtractError> {
    if depth > MAX_TOML_NESTING_DEPTH {
        return Err(ERRORS.input_limit.error(format!(
            "TOML nesting depth exceeds the maximum of {MAX_TOML_NESTING_DEPTH}"
        )));
    }
    match value {
        toml::Value::Array(values) => {
            for value in values {
                validate_value_limits(value, depth + 1)?;
            }
        }
        toml::Value::Table(values) => {
            for value in values.values() {
                validate_value_limits(value, depth + 1)?;
            }
        }
        toml::Value::String(_)
        | toml::Value::Integer(_)
        | toml::Value::Float(_)
        | toml::Value::Boolean(_)
        | toml::Value::Datetime(_) => {}
    }
    Ok(())
}

fn reject_dynamic_key(key: &str, path: &[TomlPathSegment]) -> Result<(), ExtractError> {
    let segments = raw_text::parse_raw_text_segments(key)
        .map_err(|error| ERRORS.map_raw_text(error, &format_path(path)))?;
    if segments
        .iter()
        .any(|segment| matches!(segment, raw_text::RawTextSegment::Variable(_)))
    {
        return Err(ERRORS.value.error(
            "TOML table and value keys must be static; placeholders in keys are unsupported",
        ));
    }
    Ok(())
}

fn parse_document(source: &str, template: bool) -> Result<toml::Value, ExtractError> {
    toml::from_str::<toml::Value>(source).map_err(|error| {
        let message = error.to_string();
        if message.contains("duplicate key") {
            ERRORS.duplicate.with_source(message, error)
        } else if template && source.contains("{{") {
            ERRORS.value.with_source(
                "TOML placeholders are only supported in basic or literal string values",
                error,
            )
        } else if template {
            ERRORS.template.with_source(
                format!("TOML template is not a supported known document: {message}"),
                error,
            )
        } else {
            ERRORS.malformed.with_source(
                format!("TOML parser rejected rendered input: {message}"),
                error,
            )
        }
    })
}

fn validate_parse_depth(source: &str) -> Result<(), ExtractError> {
    let mut depth = 0;
    let mut quote: Option<(u8, bool)> = None;
    let mut comment = false;
    let bytes = source.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];
        if comment {
            if byte == b'\n' {
                comment = false;
            }
            index += 1;
            continue;
        }
        if let Some((delimiter, multiline)) = quote {
            if multiline && bytes.get(index..index + 3) == Some(&[delimiter; 3]) {
                quote = None;
                index += 3;
            } else if !multiline && delimiter == b'"' && byte == b'\\' {
                index = index.saturating_add(2).min(bytes.len());
            } else if byte == delimiter {
                quote = None;
                index += 1;
            } else {
                index += 1;
            }
            continue;
        }
        match byte {
            b'"' | b'\'' => {
                let multiline = bytes.get(index..index + 3) == Some(&[byte; 3]);
                quote = Some((byte, multiline));
                index += if multiline { 3 } else { 1 };
            }
            b'#' => {
                comment = true;
                index += 1;
            }
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_TOML_NESTING_DEPTH {
                    return Err(ERRORS.input_limit.error(format!(
                        "TOML nesting depth exceeds the maximum of {MAX_TOML_NESTING_DEPTH}"
                    )));
                }
                index += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                index += 1;
            }
            _ => index += 1,
        }
    }
    Ok(())
}

fn format_path(path: &[TomlPathSegment]) -> String {
    let mut result = String::from("$");
    for segment in path {
        match segment {
            TomlPathSegment::TableKey { key } => {
                let _ = write!(result, ".{key}");
            }
            TomlPathSegment::ArrayIndex { index } => {
                let _ = write!(result, "[{index}]");
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::extract_toml;
    use crate::extract::{ExtractFormat, ExtractRequest};
    use crate::types::VariableName;

    #[test]
    fn reports_occurrence_ambiguity_for_repeated_variable_paths() {
        let request = ExtractRequest::new(
            "[first]\nvalue = \"{{ value }}\"\n[second]\nvalue = \"{{ value }}\"\n",
            "[first]\nvalue = \"Ada\"\n[second]\nvalue = \"Ada\"\n",
            ExtractFormat::Toml,
            &[],
            &[],
        );
        let report = extract_toml(&request).unwrap();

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
            diagnostic.code == crate::diagnostics::DiagnosticCode::ErrExtractTomlAmbiguous
        }));
        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == crate::diagnostics::DiagnosticCode::WarnExtractLowConfidence
        }));
    }
}
