//! Deterministic structural matching for known-template YAML.

use crate::messages::{
    DUPLICATE_YAML_MAPPING, YAML_NESTING_DEPTH, YAML_PARSER_REJECTED, YAML_TEMPLATE_IS,
};
use crate::yaml_events::{Policy, Yaml};

use super::error::YAML as ERRORS;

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

fn parse_input(source: &str, template: bool) -> Result<Yaml, ComposeError> {
    if template {
        structural::Format::Yaml.reject_statements(source)?;
    }
    match crate::yaml_events::parse(source, Policy::EXTRACT) {
        Ok(Some(value)) => Ok(value),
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
        crate::yaml_events::YamlErrorKind::UnresolvedAlias => super::error::YAML_ALIAS
            .error("YAML anchors, aliases, or tags are unsupported in extraction input"),
        _ if template => ERRORS
            .template
            .error(sc_error::fill(YAML_TEMPLATE_IS, &[&message])),
        _ => ERRORS
            .malformed
            .error(sc_error::fill(YAML_PARSER_REJECTED, &[&message])),
    }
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

    fn run(template: &str, rendered: &str) -> Result<(), crate::ComposeError> {
        extract_yaml(&ExtractRequest::new(
            template,
            rendered,
            ExtractFormat::Yaml,
            &[],
            &[],
        ))
        .map(|_| ())
    }

    #[test]
    fn scalar_equality_follows_the_extract_contract() {
        for (template, rendered, matches) in [
            ("1", "1.0", true),
            ("1e3", "1000", true),
            ("0x10", "16", true),
            (".nan", ".nan", true),
            (".nan", "null", false),
            ("null", ".nan", false),
            (".inf", "null", false),
            ("null", ".inf", false),
            (".inf", ".nan", false),
            ("0.0", "-0.0", false),
        ] {
            let result = run(&format!("v: {template}\n"), &format!("v: {rendered}\n"));
            match result {
                Ok(()) => assert!(matches, "{template} vs {rendered} must mismatch"),
                Err(error) => {
                    assert!(!matches, "{template} vs {rendered}: {error:?}");
                    assert_eq!(error.code(), crate::codes::ERR_EXTRACT_YAML_SHAPE_MISMATCH);
                }
            }
        }
    }

    #[test]
    fn plain_and_block_scalars_with_feature_characters_are_accepted() {
        for value in ["salt &pepper", "a !b"] {
            let document = format!("v: {value}\n");
            run(&document, &document).unwrap();
        }
        for document in [
            "v: |\n  &a *b !c\n  ! & *\n",
            "v: ['[[[', []]\n",
            "v: \"text\\\"\n  [[[\"\n",
        ] {
            run(document, document).unwrap();
        }
    }

    #[test]
    fn undefined_alias_after_non_ascii_text_is_refused() {
        let error = run("é: 1\n", "é: *x\n").unwrap_err();
        assert_eq!(
            error.code(),
            crate::codes::ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED
        );
    }

    #[test]
    fn decoder_depth_is_the_only_yaml_depth_limit() {
        let nested = |depth: usize| format!("{}1{}\n", "[".repeat(depth), "]".repeat(depth));
        run(&nested(64), &nested(64)).unwrap();
        let error = run(&nested(65), &nested(65)).unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_EXTRACT_INPUT_LIMIT);
    }
}
