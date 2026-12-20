//! Deterministic structural matching for the supported XML extraction subset.

use crate::messages::TEMPLATE_FRONTMATTER_IS_2;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error as StdError;

use serde::{Deserialize, Serialize};

use crate::error::RecoveryHintKind;
use crate::frontmatter::parse_template_document;

use super::confidence::evidence_confidence;
use super::error::XML as ERRORS;
use super::xml_prefix::{RemovedPrefix, normalize_rendered};
use super::{
    ComposeError, ExtractRequest, ExtractionDiagnostic, ExtractionDiagnosticKind,
    ExtractionOccurrence, ExtractionReport, raw_text,
};
use xml_evidence::{
    Capture, Evidence, collect_expected_evidence, collect_template_occurrences, path_exists,
};
use xml_model::{XmlDocument, XmlElement, XmlElementId, XmlNode, parse_xml};

#[path = "xml_evidence.rs"]
mod xml_evidence;
#[path = "xml_match.rs"]
mod xml_match;
#[path = "xml_model.rs"]
mod xml_model;
#[path = "xml_reject.rs"]
mod xml_reject;
#[path = "xml_serialize.rs"]
mod xml_serialize;

use super::pipeline::{
    MAXIMUM_INPUT_BYTES as MAX_XML_INPUT_BYTES, MAXIMUM_OCCURRENCES as MAX_XML_OCCURRENCES,
};

/// XML element/attribute path evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum XmlPathSegment {
    /// An XML element and its zero-based ordinal among same-named siblings.
    Element {
        /// Element name.
        name: String,
        /// Zero-based sibling ordinal.
        ordinal: usize,
    },
    /// An XML attribute on the preceding element path.
    Attribute {
        /// Attribute name.
        name: String,
    },
}

/// XML source evidence for a recovered scalar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum XmlExtractionSource {
    /// The scalar was recovered from an XML attribute.
    Attribute {
        /// Attribute name.
        name: String,
    },
    /// The scalar was recovered from an XML text node.
    TextNode,
    /// The value occupies an element's complete content and may include
    /// canonicalized child markup.
    ElementContent,
}

/// XML occurrence report entry.
pub type XmlExtractionOccurrence = ExtractionOccurrence<XmlPathSegment, XmlExtractionSource>;

/// XML report over the generic extraction contract.
pub type XmlExtractionReport = ExtractionReport<XmlPathSegment, XmlExtractionSource>;

/// Extract values from a known XML template and rendered XML document.
pub(crate) fn extract_xml(
    request: &ExtractRequest<'_>,
) -> Result<XmlExtractionReport, ComposeError> {
    validate_input_size(request.template, "template")?;
    validate_input_size(request.rendered, "rendered XML")?;
    let parsed_template = parse_template_document(request.template).map_err(|error| {
        crate::extract::error::unsupported(
            sc_error::fill(TEMPLATE_FRONTMATTER_IS_2, &[&error]),
            unsupported_hint(),
        )
        .with_source(error)
    })?;
    let template_source = parsed_template.body();
    let normalized = normalize_rendered(request.rendered)?;
    xml_reject::reject_unsupported_template_syntax(template_source)?;
    xml_reject::reject_dynamic_element_syntax(template_source)?;
    let template = parse_xml(template_source)?;
    let rendered = parse_xml(&normalized.source)?;
    xml_reject::reject_dynamic_element_names(&template)?;
    xml_reject::reject_namespaces(&template)?;
    xml_reject::reject_namespaces(&rendered)?;

    if let Some(mut report) = missing_occurrence_report(&template, &rendered, request)? {
        if let Some(prefix) = normalized.removed.as_ref() {
            report
                .diagnostics
                .insert(0, dirty_prefix_diagnostic(prefix));
        }
        return Ok(report);
    }

    let mut captures = Vec::new();
    let mut evidence = Evidence::default();
    collect_expected_evidence(&template, template.root, &mut evidence)?;
    let mut root_path = vec![XmlPathSegment::Element {
        name: template.element(template.root).name.clone(),
        ordinal: 0,
    }];
    xml_match::match_element(
        &template,
        template.root,
        &rendered,
        rendered.root,
        &mut root_path,
        &mut captures,
        &mut evidence,
    )?;

    let (values, occurrences) = super::collect_captures(
        request,
        captures.into_iter().map(|capture| {
            (
                capture.variable,
                capture.path,
                capture.source,
                capture.rendered_text,
            )
        }),
    );
    let mut diagnostics = normalized
        .removed
        .as_ref()
        .map(dirty_prefix_diagnostic)
        .into_iter()
        .collect::<Vec<_>>();

    let confidence = report_confidence(&evidence, &mut diagnostics);

    XmlExtractionReport::new(values, occurrences, confidence, diagnostics)
}

fn report_confidence(evidence: &Evidence, diagnostics: &mut Vec<ExtractionDiagnostic>) -> f64 {
    let evidence_total = evidence.expected_structural + evidence.expected_static;
    let matched_evidence = evidence.structural_matches + evidence.static_matches;
    let confidence = evidence_confidence(matched_evidence, evidence_total);
    if confidence < 0.75 {
        diagnostics.push(ExtractionDiagnostic::new(
            crate::codes::WARN_EXTRACT_LOW_CONFIDENCE,
            ExtractionDiagnosticKind::NotObserved,
            "insufficient structural or static evidence for a high-confidence extraction",
            None,
        ));
    }

    confidence
}

fn dirty_prefix_diagnostic(prefix: &RemovedPrefix) -> ExtractionDiagnostic {
    ExtractionDiagnostic::new(
        crate::codes::WARN_EXTRACT_DIRTY_PREFIX_STRIPPED,
        ExtractionDiagnosticKind::NotObserved,
        sc_error::fill(
            crate::codes::WARN_EXTRACT_DIRTY_PREFIX_STRIPPED.message(),
            &[&prefix.byte_end, &prefix.line, &prefix.column],
        ),
        None,
    )
}

fn missing_occurrence_report(
    template: &XmlDocument,
    rendered: &XmlDocument,
    request: &ExtractRequest<'_>,
) -> Result<Option<XmlExtractionReport>, ComposeError> {
    let mut template_occurrences = Vec::new();
    collect_template_occurrences(
        template,
        template.root,
        &mut vec![XmlPathSegment::Element {
            name: template.element(template.root).name.clone(),
            ordinal: 0,
        }],
        &mut template_occurrences,
    )?;
    let missing_variables = template_occurrences
        .iter()
        .filter(|occurrence| request.selects(&occurrence.variable))
        .filter(|occurrence| !path_exists(rendered, rendered.root, &occurrence.path))
        .map(|occurrence| occurrence.variable.clone())
        .collect::<BTreeSet<_>>();
    if missing_variables.is_empty() {
        return Ok(None);
    }
    let mut diagnostics = missing_variables
        .into_iter()
        .map(|variable| {
            ExtractionDiagnostic::new(
                crate::codes::WARN_EXTRACT_NOT_OBSERVED,
                ExtractionDiagnosticKind::NotObserved,
                sc_error::fill(
                    crate::codes::WARN_EXTRACT_NOT_OBSERVED.message(),
                    &[&variable],
                ),
                None,
            )
        })
        .collect::<Vec<_>>();
    diagnostics.push(ExtractionDiagnostic::new(
        crate::codes::WARN_EXTRACT_LOW_CONFIDENCE,
        ExtractionDiagnosticKind::NotObserved,
        "no structural occurrence was observed for the selected variables",
        None,
    ));
    Ok(Some(XmlExtractionReport::new(
        BTreeMap::new(),
        Vec::new(),
        0.0,
        diagnostics,
    )?))
}

fn is_single_variable(value: &str) -> bool {
    value.trim().starts_with("{{") && value.trim().ends_with("}}")
}

fn parse_value_segments<'a>(
    value: &'a str,
    path: &[XmlPathSegment],
) -> Result<Vec<raw_text::RawTextSegment<'a>>, ComposeError> {
    raw_text::parse_raw_text_segments(value).map_err(|error| map_raw_text_error(error, path))
}

fn map_raw_text_error(error: raw_text::RawTextMatchError, path: &[XmlPathSegment]) -> ComposeError {
    super::error::map_raw_text(
        error,
        &ERRORS.template,
        &ERRORS.shape,
        Some(&format_path(path)),
        Some("select one XML occurrence path or rename the repeated variable"),
    )
}

fn format_path(path: &[XmlPathSegment]) -> String {
    let mut result = String::from("$");
    for segment in path {
        match segment {
            XmlPathSegment::Element { name, ordinal } => {
                result.push('.');
                result.push_str(name);
                result.push('[');
                result.push_str(&ordinal.to_string());
                result.push(']');
            }
            XmlPathSegment::Attribute { name } => {
                result.push_str(".@");
                result.push_str(name);
            }
        }
    }
    result
}

fn validate_input_size(source: &str, label: &str) -> Result<(), ComposeError> {
    super::input_limits::validate_input_size(
        source,
        label,
        "XML",
        MAX_XML_INPUT_BYTES,
        &ERRORS.input_limit,
    )
}

fn malformed(message: String) -> ComposeError {
    crate::extract::error::malformed(message, malformed_hint())
}

fn malformed_with_source<E>(message: String, source: E) -> ComposeError
where
    E: StdError + Send + Sync + 'static,
{
    crate::extract::error::malformed(message, malformed_hint()).with_source(source)
}

pub(super) fn unsupported_hint() -> RecoveryHintKind {
    RecoveryHintKind::UnsupportedConstruct {
        description: "replace it with supported XML scalar placeholders and static structure"
            .to_owned(),
    }
}

pub(super) fn malformed_hint() -> RecoveryHintKind {
    RecoveryHintKind::InspectInput {
        description: "inspect the rendered XML for well-formed elements and entities".to_owned(),
    }
}
