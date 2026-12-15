//! Known-template extraction for unstructured raw text.

use crate::messages::RAW_TEXT_TEMPLATE;
use serde::{Deserialize, Serialize};

use crate::diagnostics::DiagnosticCode;
use crate::error::RecoveryHintKind;
use crate::frontmatter::parse_template_document;

use super::raw_text::RawTextMatchError;
use super::{
    ExtractError, ExtractRequest, ExtractionDiagnostic, ExtractionDiagnosticKind, ExtractionReport,
    raw_text,
};

/// Raw-text byte and line/column evidence for one captured value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawPathSegment {
    /// Zero-based inclusive byte offset in the rendered source.
    pub byte_start: usize,
    /// Zero-based exclusive byte offset in the rendered source.
    pub byte_end: usize,
    /// One-based line containing the beginning of the span.
    pub line: usize,
    /// One-based column containing the beginning of the span.
    pub column: usize,
}

/// Source evidence for a raw-text capture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RawExtractionSource {
    /// The value was captured from a rendered text span.
    TextSpan,
}

/// Raw-text extraction report.
pub type RawExtractionReport = ExtractionReport<RawPathSegment, RawExtractionSource>;

/// Extract values from a known template and rendered unstructured text.
pub(crate) fn extract_raw(
    request: &ExtractRequest<'_>,
) -> Result<RawExtractionReport, ExtractError> {
    let parsed_template = parse_template_document(request.template)
        .map_err(|error| template_error(crate::fill(RAW_TEXT_TEMPLATE, &[&error])))?;
    let template = parsed_template.body();
    if template.contains("{%") || template.contains("{#") {
        return Err(template_error(
            "raw-text extraction does not support Jinja statements or comments",
        ));
    }

    let segments = raw_text::parse_raw_text_segments(template).map_err(raw_error)?;
    let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
        segments: &segments,
        rendered_candidate: request.rendered,
    })
    .map_err(raw_error)?;

    let (values, occurrences) = super::collect_captures(
        request,
        matched.captures.into_iter().map(|capture| {
            let (line, column) = super::line_column(request.rendered, capture.span.start);
            (
                capture.variable,
                vec![RawPathSegment {
                    byte_start: capture.span.start,
                    byte_end: capture.span.end,
                    line,
                    column,
                }],
                RawExtractionSource::TextSpan,
                capture.rendered_text,
            )
        }),
    );

    let static_evidence = segments
        .iter()
        .filter(|segment| matches!(segment, raw_text::RawTextSegment::Static(value) if !value.is_empty()))
        .count();
    let variable_evidence = segments
        .iter()
        .filter(|segment| matches!(segment, raw_text::RawTextSegment::Variable(_)))
        .count();
    let matched_variables = if matched.static_matches == 0 {
        0
    } else {
        variable_evidence
    };
    let confidence = super::confidence::evidence_confidence(
        matched.static_matches.saturating_add(matched_variables),
        static_evidence.saturating_add(variable_evidence),
    );
    let diagnostics = if confidence == 0.0 && !occurrences.is_empty() {
        vec![ExtractionDiagnostic::new(
            DiagnosticCode::WarnExtractLowConfidence,
            ExtractionDiagnosticKind::NotObserved,
            "raw-text capture has no static anchor; confidence is reduced",
            None,
        )]
    } else {
        Vec::new()
    };

    RawExtractionReport::new(values, occurrences, confidence, diagnostics)
}

fn template_error(message: impl Into<String>) -> ExtractError {
    ExtractError::format_error(
        DiagnosticCode::ErrExtractTemplateUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        message,
        RecoveryHintKind::UnsupportedConstruct {
            description: "use static text and double-brace scalar placeholders".to_owned(),
        },
    )
}

fn raw_error(error: RawTextMatchError) -> ExtractError {
    match error {
        RawTextMatchError::InvalidTemplate { span, message } => ExtractError::format_error(
            DiagnosticCode::ErrExtractTemplateUnsupported,
            ExtractionDiagnosticKind::Unsupported,
            raw_text::format_diagnostic_message(&message, span),
            RecoveryHintKind::UnsupportedConstruct {
                description:
                    "use static text and double-brace scalar placeholders in the known template"
                        .to_owned(),
            },
        ),
        RawTextMatchError::StaticMismatch { span, message } => ExtractError::format_error(
            DiagnosticCode::ErrExtractRawStaticMismatch,
            ExtractionDiagnosticKind::Unsupported,
            raw_text::format_diagnostic_message(&message, span),
            RecoveryHintKind::InspectInput {
                description: "align rendered static text with the known template".to_owned(),
            },
        ),
        RawTextMatchError::AmbiguousDelimiter { span, message } => {
            ExtractError::ambiguous_delimiter(raw_text::format_diagnostic_message(&message, span))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VariableName;

    fn request<'a>(template: &'a str, rendered: &'a str) -> ExtractRequest<'a> {
        ExtractRequest::new(
            template,
            rendered,
            super::super::ExtractFormat::Raw,
            &[],
            &[],
        )
    }

    #[test]
    fn extracts_markdown_values_with_raw_spans() {
        let report = extract_raw(&request(
            "# {{ title }}\n\nOwner: {{ owner }}",
            "# Launch\n\nOwner: Ada",
        ))
        .expect("raw extraction");

        assert_eq!(
            report.values[&VariableName::new("title").unwrap()],
            "Launch"
        );
        assert_eq!(report.values[&VariableName::new("owner").unwrap()], "Ada");
        assert_eq!(report.occurrences[0].path[0].byte_start, 2);
        assert_eq!(report.occurrences[0].path[0].line, 1);
        assert_eq!(report.occurrences[0].path[0].column, 3);
        assert_eq!(report.occurrences[1].path[0].line, 3);
    }

    #[test]
    fn filters_keep_matching_context_but_remove_reported_values() {
        let include = vec![VariableName::new("owner").unwrap()];
        let request = ExtractRequest::new(
            "Title: {{ title }}; Owner: {{ owner }}",
            "Title: Launch; Owner: Ada",
            super::super::ExtractFormat::Raw,
            &include,
            &[],
        );
        let report = extract_raw(&request).expect("raw extraction");

        assert_eq!(report.values.len(), 1);
        assert_eq!(report.values[&VariableName::new("owner").unwrap()], "Ada");
        assert_eq!(report.occurrences.len(), 1);

        let exclude = vec![VariableName::new("title").unwrap()];
        let request = ExtractRequest::new(
            "Title: {{ title }}; Owner: {{ owner }}",
            "Title: Launch; Owner: Ada",
            super::super::ExtractFormat::Raw,
            &[],
            &exclude,
        );
        let report = extract_raw(&request).expect("raw extraction");
        assert_eq!(report.values[&VariableName::new("owner").unwrap()], "Ada");
        assert!(
            !report
                .values
                .contains_key(&VariableName::new("title").unwrap())
        );
        assert_eq!(report.occurrences.len(), 1);
    }

    #[test]
    fn pure_variable_is_recovered_with_low_confidence_warning() {
        let report = extract_raw(&request("{{ value }}", "anything")).expect("raw extraction");

        assert_eq!(
            report.values[&VariableName::new("value").unwrap()],
            "anything"
        );
        assert!(report.confidence.abs() < f64::EPSILON);
        assert_eq!(
            report.diagnostics[0].code,
            DiagnosticCode::WarnExtractLowConfidence
        );
    }

    #[test]
    fn raw_mode_rejects_statements_static_mismatches_and_adjacent_variables() {
        for (template, rendered, code) in [
            (
                "{% for item in items %}{{ item }}{% endfor %}",
                "one",
                DiagnosticCode::ErrExtractTemplateUnsupported,
            ),
            (
                "Hello {{ name }}",
                "Goodbye Ada",
                DiagnosticCode::ErrExtractRawStaticMismatch,
            ),
            (
                "{{ first }}{{ second }}",
                "AdaJones",
                DiagnosticCode::ErrExtractAmbiguous,
            ),
        ] {
            assert_eq!(
                extract_raw(&request(template, rendered))
                    .unwrap_err()
                    .code(),
                code
            );
        }

        for template in ["Hello {{ name", "Value: {{{ value }}}"] {
            assert_eq!(
                extract_raw(&request(template, "anything"))
                    .unwrap_err()
                    .code(),
                DiagnosticCode::ErrExtractTemplateUnsupported
            );
        }
    }

    #[test]
    fn static_and_escaped_markdown_text_remain_supported() {
        let report = extract_raw(&request(r"## \*note\*", r"## \*note\*")).expect("raw extraction");

        assert!(report.values.is_empty());
        assert!(report.occurrences.is_empty());
        assert!(report.diagnostics.is_empty());
        assert!((report.confidence - 1.0).abs() < f64::EPSILON);
    }
}
