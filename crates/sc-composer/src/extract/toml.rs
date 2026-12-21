//! Deterministic structural matching for known-template TOML.

use super::error::TOML as ERRORS;
use super::{ComposeError, ExtractRequest, ExtractionReport, placeholder, structural};
use crate::messages::{TOML_NESTING_DEPTH, TOML_PARSER_REJECTED, TOML_TEMPLATE_IS};

use super::pipeline::MAXIMUM_NESTING_DEPTH;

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
) -> Result<TomlExtractionReport, ComposeError> {
    super::pipeline::extract(
        request,
        &super::pipeline::FormatSpec {
            format: structural::Format::Toml,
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

fn parse_input(source: &str, template: bool) -> Result<toml::Value, ComposeError> {
    validate_parse_depth(source)?;
    if template {
        structural::Format::Toml.reject_statements(source)?;
    }
    parse_document(source, template)
}

fn validate_value_limits(value: &toml::Value, depth: usize) -> Result<(), ComposeError> {
    if depth > MAXIMUM_NESTING_DEPTH {
        return Err(ERRORS.input_limit.error(sc_error::fill(
            TOML_NESTING_DEPTH,
            &[&MAXIMUM_NESTING_DEPTH],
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
fn is_duplicate_toml_error(error: &toml::de::Error) -> bool {
    // `message()` is the parser's reason alone; `Display` also quotes the input line.
    error.message().contains("duplicate key")
}

fn parse_document(source: &str, template: bool) -> Result<toml::Value, ComposeError> {
    toml::from_str::<toml::Value>(source).map_err(|error| {
        if is_duplicate_toml_error(&error) {
            // The key is the input text at the error's typed span, never the error's own text.
            let context = error.span().and_then(|span| source.get(span)).map_or_else(
                || crate::messages::DUPLICATE_KEY_UNNAMED.to_owned(),
                |key| sc_error::fill(crate::messages::DUPLICATE_KEY_IN_EXTRACTED_INPUT, &[&key]),
            );
            ERRORS.duplicate.with_source(context, error)
        } else if template && placeholder::toml_error_in_placeholder(source, &error) {
            ERRORS.value.with_source(
                "TOML placeholders are only supported in basic or literal string values",
                error,
            )
        } else if template {
            ERRORS
                .template
                .with_source(TOML_TEMPLATE_IS.to_owned(), error)
        } else {
            ERRORS
                .malformed
                .with_source(TOML_PARSER_REJECTED.to_owned(), error)
        }
    })
}

fn validate_parse_depth(source: &str) -> Result<(), ComposeError> {
    if crate::nesting::Nesting::default()
        .excessive_depth(source, MAXIMUM_NESTING_DEPTH, crate::nesting::Syntax::Toml)
        .is_some()
    {
        return Err(ERRORS.input_limit.error(sc_error::fill(
            TOML_NESTING_DEPTH,
            &[&MAXIMUM_NESTING_DEPTH],
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::extract_toml;
    use crate::extract::{ExtractFormat, ExtractRequest};
    use crate::types::VariableName;

    #[test]
    fn a_duplicate_key_is_named_from_its_span_and_the_parse_error_is_the_one_cause() {
        let request = ExtractRequest::new(
            "a = \"{{ x }}\"\n",
            "a = \"1\"\na = \"2\"\n",
            ExtractFormat::Toml,
            &[],
            &[],
        );
        let error = extract_toml(&request).unwrap_err();
        assert_eq!(error.message(), "duplicate key in extracted input: a");
        let cause = std::error::Error::source(&error).unwrap().to_string();
        assert!(cause.contains("duplicate key"), "{cause}");
        assert!(
            !error.message().contains("duplicate key\n"),
            "{}",
            error.message()
        );
    }

    #[test]
    fn input_text_that_says_duplicate_key_is_not_a_duplicate_key() {
        let request = ExtractRequest::new(
            "a = \"{{ x }}\"\n",
            "a = \"duplicate key (unterminated)\n",
            ExtractFormat::Toml,
            &[],
            &[],
        );
        let error = extract_toml(&request).unwrap_err();
        assert_eq!(error.code(), Some(crate::codes::ERR_EXTRACT_TOML_MALFORMED));
    }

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
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_EXTRACT_TOML_AMBIGUOUS })
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::WARN_EXTRACT_LOW_CONFIDENCE })
        );
    }
}
