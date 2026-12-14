//! Deterministic structural matching for known-template TOML.

use super::error::TOML as ERRORS;
use super::{ExtractError, ExtractRequest, ExtractionReport, structural};

const MAX_TOML_NESTING_DEPTH: usize = 64;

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

pub(crate) fn extract_toml(
    request: &ExtractRequest<'_>,
) -> Result<TomlExtractionReport, ExtractError> {
    super::pipeline::extract(
        request,
        &super::pipeline::FormatSpec {
            format: structural::Format::Toml,
            empty_confidence: 1.0,
            validate_values: Some(|template, rendered| {
                validate_value_limits(template, 0)?;
                validate_value_limits(rendered, 0)
            }),
        },
        parse_input,
        |value| structural::Node::toml(value),
        |segment| match segment {
            structural::Segment::Key(key) => TomlPathSegment::TableKey { key },
            structural::Segment::Index(index) => TomlPathSegment::ArrayIndex { index },
        },
        TomlExtractionSource::StringValue,
    )
}

fn parse_input(source: &str, template: bool) -> Result<toml::Value, ExtractError> {
    validate_parse_depth(source)?;
    if template {
        structural::Format::Toml.reject_statements(source)?;
    }
    parse_document(source, template)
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

/// TOML 0.9.11 rejects duplicate keys before a seed runs and exposes no typed
/// error kind. Keep this third-party wording dependency in one adapter so the
/// existing duplicate-code tests reveal an incompatible TOML upgrade.
fn is_duplicate_toml_error(message: &str) -> bool {
    message.contains("duplicate key")
}

fn parse_document(source: &str, template: bool) -> Result<toml::Value, ExtractError> {
    toml::from_str::<toml::Value>(source).map_err(|error| {
        let message = error.to_string();
        if is_duplicate_toml_error(&message) {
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
