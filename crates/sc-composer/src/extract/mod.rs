//! Pure known-template extraction contract and report model.

use crate::messages::{
    DUPLICATE_EXCLUDE_VARIABLE, DUPLICATE_INCLUDE_VARIABLE, VARIABLE_APPEARS_IN,
    VARIABLE_HAS_MULTIPLE,
};
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::diagnostics::DiagnosticCode;
use crate::types::VariableName;

mod confidence;
mod error;
mod input_limits;
mod json;
mod pipeline;
mod raw;
pub(crate) mod raw_text;
mod structural;
mod toml;
mod xml;
mod xml_prefix;
mod yaml;

use crate::template_scanner::line_column;

#[cfg(test)]
mod tests;

pub use error::ExtractError;
pub use json::{JsonExtractionReport, JsonExtractionSource, JsonPathSegment};
pub use raw::{RawExtractionReport, RawExtractionSource, RawPathSegment};
pub use toml::{TomlExtractionReport, TomlExtractionSource, TomlPathSegment};
pub use xml::{XmlExtractionOccurrence, XmlExtractionReport, XmlExtractionSource, XmlPathSegment};
pub use yaml::{YamlExtractionReport, YamlExtractionSource, YamlPathSegment};

/// Structural path segment used by the format-dispatching entry point.
///
/// Format adapters use [`XmlPathSegment`] and [`JsonPathSegment`] internally;
/// this sum type only bridges their reports through [`extract`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExtractionPathSegment {
    /// An XML-specific path segment.
    Xml(XmlPathSegment),
    /// A JSON-specific path segment.
    Json(JsonPathSegment),
    /// A YAML-specific path segment.
    Yaml(YamlPathSegment),
    /// A TOML-specific path segment.
    Toml(TomlPathSegment),
    /// A raw-text span in the rendered source.
    Raw(RawPathSegment),
}

/// Source evidence used by the format-dispatching entry point.
///
/// Format adapters use [`XmlExtractionSource`] and [`JsonExtractionSource`]
/// internally; this sum type only bridges their reports through [`extract`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExtractionSource {
    /// An XML-specific source descriptor.
    Xml(XmlExtractionSource),
    /// A JSON-specific source descriptor.
    Json(JsonExtractionSource),
    /// A YAML-specific source descriptor.
    Yaml(YamlExtractionSource),
    /// A TOML-specific source descriptor.
    Toml(TomlExtractionSource),
    /// A raw-text source span.
    Raw(RawExtractionSource),
}

impl ExtractionSource {
    /// Stable source kind used by presentation adapters.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Xml(XmlExtractionSource::Attribute { .. }) => "attribute",
            Self::Xml(XmlExtractionSource::TextNode) => "text_node",
            Self::Xml(XmlExtractionSource::ElementContent) => "element_content",
            Self::Json(JsonExtractionSource::StringValue)
            | Self::Toml(TomlExtractionSource::StringValue) => "string_value",
            Self::Yaml(YamlExtractionSource::StringScalar) => "string_scalar",
            Self::Raw(RawExtractionSource::TextSpan) => "text_span",
        }
    }
    /// Attribute name, when this source names an XML attribute.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Xml(XmlExtractionSource::Attribute { name }) => Some(name),
            _ => None,
        }
    }
}

impl ExtractionPathSegment {
    /// Stable segment kind used by presentation adapters.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Xml(XmlPathSegment::Element { .. }) => "element",
            Self::Xml(XmlPathSegment::Attribute { .. }) => "attribute",
            Self::Json(JsonPathSegment::ObjectKey { .. }) => "object_key",
            Self::Json(JsonPathSegment::ArrayIndex { .. })
            | Self::Toml(TomlPathSegment::ArrayIndex { .. }) => "array_index",
            Self::Yaml(YamlPathSegment::MappingKey { .. }) => "mapping_key",
            Self::Yaml(YamlPathSegment::SequenceIndex { .. }) => "sequence_index",
            Self::Toml(TomlPathSegment::TableKey { .. }) => "table_key",
            Self::Raw(_) => "text_span",
        }
    }
    /// Element, attribute or mapping-key name, when present.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Xml(
                XmlPathSegment::Element { name, .. } | XmlPathSegment::Attribute { name },
            ) => Some(name),
            Self::Json(JsonPathSegment::ObjectKey { key })
            | Self::Yaml(YamlPathSegment::MappingKey { key })
            | Self::Toml(TomlPathSegment::TableKey { key }) => Some(key),
            _ => None,
        }
    }
    /// XML element ordinal or sequence/array index, when present.
    #[must_use]
    pub const fn ordinal(&self) -> Option<usize> {
        match self {
            Self::Xml(XmlPathSegment::Element { ordinal, .. }) => Some(*ordinal),
            Self::Json(JsonPathSegment::ArrayIndex { index })
            | Self::Toml(TomlPathSegment::ArrayIndex { index })
            | Self::Yaml(YamlPathSegment::SequenceIndex { index }) => Some(*index),
            _ => None,
        }
    }
}

/// Output format supported by the initial extraction contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExtractFormat {
    /// Known-template XML output.
    Xml,
    /// Known-template JSON output.
    Json,
    /// Known-template YAML output.
    Yaml,
    /// Known-template TOML output.
    Toml,
    /// Known-template raw text.
    Raw,
}

impl ExtractFormat {
    /// Return the stable lowercase wire spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Xml => "xml",
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Raw => "raw",
        }
    }
}

#[cfg(test)]
mod format_wire_tests {
    use super::ExtractFormat;

    #[test]
    fn format_names_match_serde_wire_names() {
        for format in [
            ExtractFormat::Xml,
            ExtractFormat::Json,
            ExtractFormat::Yaml,
            ExtractFormat::Toml,
            ExtractFormat::Raw,
        ] {
            assert_eq!(serde_json::to_value(format).unwrap(), format.as_str());
        }
    }
}

/// In-memory request for known-template extraction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractRequest<'a> {
    /// The known template source.
    pub template: &'a str,
    /// The rendered output source.
    pub rendered: &'a str,
    /// Format of the rendered output.
    pub format: ExtractFormat,
    /// Variables to include, or an empty slice for no include filter.
    pub include: &'a [VariableName],
    /// Variables to exclude, or an empty slice for no exclude filter.
    pub exclude: &'a [VariableName],
}

impl<'a> ExtractRequest<'a> {
    pub(crate) fn selects(&self, variable: &VariableName) -> bool {
        (self.include.is_empty() || self.include.contains(variable))
            && !self.exclude.contains(variable)
    }

    /// Create an in-memory extraction request.
    #[must_use]
    pub const fn new(
        template: &'a str,
        rendered: &'a str,
        format: ExtractFormat,
        include: &'a [VariableName],
        exclude: &'a [VariableName],
    ) -> Self {
        Self {
            template,
            rendered,
            format,
            include,
            exclude,
        }
    }

    /// Validate request shape without reading files or performing extraction.
    ///
    /// # Errors
    ///
    /// Returns [`ExtractError::InvalidRequest`] for empty sources, duplicate
    /// filters, or a variable present in both filters.
    pub fn validate(&self) -> Result<(), ExtractError> {
        if self.template.trim().is_empty() {
            return Err(ExtractError::invalid_request(
                "template source must not be empty",
            ));
        }
        if self.rendered.trim().is_empty() {
            return Err(ExtractError::invalid_request(
                "rendered source must not be empty",
            ));
        }

        let mut include = BTreeSet::new();
        for variable in self.include {
            if !include.insert(variable) {
                return Err(ExtractError::invalid_request(crate::fill(
                    DUPLICATE_INCLUDE_VARIABLE,
                    &[&variable],
                )));
            }
        }

        let mut exclude = BTreeSet::new();
        for variable in self.exclude {
            if !exclude.insert(variable) {
                return Err(ExtractError::invalid_request(crate::fill(
                    DUPLICATE_EXCLUDE_VARIABLE,
                    &[&variable],
                )));
            }
            if include.contains(variable) {
                return Err(ExtractError::invalid_request(crate::fill(
                    VARIABLE_APPEARS_IN,
                    &[&variable],
                )));
            }
        }

        Ok(())
    }
}

/// Report returned by extraction, generic over format-specific path/source types.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtractionReport<P = OccurrencePathSegment, S = OccurrenceSource> {
    /// Successfully recovered string values.
    pub values: BTreeMap<VariableName, String>,
    /// Structural evidence for observed variable occurrences.
    pub occurrences: Vec<ExtractionOccurrence<P, S>>,
    /// Report-level confidence in the closed range `0.0..=1.0`.
    pub confidence: f64,
    /// Warnings and non-fatal diagnostics attached to the report.
    pub diagnostics: Vec<ExtractionDiagnostic>,
}

impl<P, S> ExtractionReport<P, S> {
    /// Construct a validated extraction report.
    ///
    /// # Errors
    ///
    /// Returns [`ExtractError::InvalidRequest`] for a non-finite or out of
    /// range confidence. Repeated variables remain in `occurrences`, but are
    /// omitted from `values` and receive an `Ambiguous` diagnostic so callers
    /// can inspect the evidence without accidentally consuming a guessed value.
    /// Such a report is also capped below the high-confidence threshold.
    pub fn new(
        values: BTreeMap<VariableName, String>,
        occurrences: Vec<ExtractionOccurrence<P, S>>,
        confidence: f64,
        diagnostics: Vec<ExtractionDiagnostic>,
    ) -> Result<Self, ExtractError> {
        Self::new_with_ambiguity_code(
            values,
            occurrences,
            confidence,
            diagnostics,
            DiagnosticCode::ErrExtractAmbiguous,
        )
    }

    /// Construct a report using a format-specific repeated-occurrence code.
    ///
    /// # Errors
    ///
    /// Returns [`ExtractError::InvalidRequest`] when confidence is not finite
    /// or falls outside the inclusive range `0.0..=1.0`.
    pub fn new_with_ambiguity_code(
        values: BTreeMap<VariableName, String>,
        occurrences: Vec<ExtractionOccurrence<P, S>>,
        mut confidence: f64,
        diagnostics: Vec<ExtractionDiagnostic>,
        ambiguity_code: DiagnosticCode,
    ) -> Result<Self, ExtractError> {
        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err(ExtractError::invalid_request(
                "confidence must be finite and within 0.0..=1.0",
            ));
        }

        let mut values = values;
        let mut diagnostics = diagnostics;
        let mut seen = BTreeSet::new();
        let mut duplicate_diagnostics = Vec::new();
        let mut has_duplicates = false;
        for (index, occurrence) in occurrences.iter().enumerate() {
            if !seen.insert(&occurrence.variable) {
                has_duplicates = true;
                values.remove(&occurrence.variable);
                duplicate_diagnostics.push(ExtractionDiagnostic::new(
                    ambiguity_code,
                    ExtractionDiagnosticKind::Ambiguous,
                    crate::fill(VARIABLE_HAS_MULTIPLE, &[&occurrence.variable]),
                    Some(OccurrenceIndex(index)),
                ));
            }
        }
        diagnostics.extend(duplicate_diagnostics);
        if has_duplicates {
            confidence = confidence.min(0.5);
            if !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == DiagnosticCode::WarnExtractLowConfidence)
            {
                diagnostics.push(ExtractionDiagnostic::new(
                    DiagnosticCode::WarnExtractLowConfidence,
                    ExtractionDiagnosticKind::NotObserved,
                    "duplicate variable occurrences prevent a high-confidence extraction",
                    None,
                ));
            }
        }

        Ok(Self {
            values,
            occurrences,
            confidence,
            diagnostics,
        })
    }
}

fn collect_captures<P, S>(
    request: &ExtractRequest<'_>,
    captures: impl IntoIterator<Item = (VariableName, Vec<P>, S, String)>,
) -> (
    BTreeMap<VariableName, String>,
    Vec<ExtractionOccurrence<P, S>>,
) {
    let mut values = BTreeMap::new();
    let mut occurrences = Vec::new();
    for (variable, path, source, rendered_text) in captures {
        if !request.selects(&variable) {
            continue;
        }
        values
            .entry(variable.clone())
            .or_insert_with(|| rendered_text.clone());
        occurrences.push(ExtractionOccurrence {
            variable,
            path,
            source,
            rendered_text: Some(rendered_text),
        });
    }
    (values, occurrences)
}

/// Evidence for one variable occurrence in a structured output.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtractionOccurrence<P = OccurrencePathSegment, S = OccurrenceSource> {
    /// Variable recovered at this occurrence.
    pub variable: VariableName,
    /// Structural path identifying this occurrence.
    pub path: Vec<P>,
    /// Format-specific source information.
    pub source: S,
    /// Rendered string observed at this occurrence.
    pub rendered_text: Option<String>,
}

/// Generic structural path segment before a format specializes the model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OccurrencePathSegment {
    /// A named container and its sibling ordinal.
    Node {
        /// Stable container label.
        label: String,
        /// Zero-based sibling ordinal.
        ordinal: usize,
    },
    /// A value leaf and its sibling ordinal.
    Value {
        /// Optional value label.
        label: Option<String>,
        /// Zero-based sibling ordinal.
        ordinal: usize,
    },
}

/// Generic source information before a format specializes the model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OccurrenceSource {
    /// A named source kind and optional label.
    Named {
        /// Format-specific source kind.
        kind: String,
        /// Optional source label.
        label: Option<String>,
    },
}

/// Stable diagnostic attached to a report or extraction error.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractionDiagnostic {
    /// Stable diagnostic code.
    pub code: DiagnosticCode,
    /// Semantic diagnostic category.
    pub kind: ExtractionDiagnosticKind,
    /// Human-readable diagnostic message.
    pub message: String,
    /// Occurrence index associated with the diagnostic, when applicable.
    pub occurrence: Option<OccurrenceIndex>,
}

impl ExtractionDiagnostic {
    /// Construct a diagnostic with stable code, category, and message.
    #[must_use]
    pub fn new(
        code: DiagnosticCode,
        kind: ExtractionDiagnosticKind,
        message: impl Into<String>,
        occurrence: Option<OccurrenceIndex>,
    ) -> Self {
        Self {
            code,
            kind,
            message: message.into(),
            occurrence,
        }
    }
}

/// Semantic category for extraction diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionDiagnosticKind {
    /// The template or format is outside the supported reversible subset.
    Unsupported,
    /// Multiple structural interpretations remain possible.
    Ambiguous,
    /// A declared occurrence was not observed in the rendered output.
    NotObserved,
    /// The template or rendered output is malformed.
    Malformed,
}

/// Stable zero-based index into a report's occurrence vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OccurrenceIndex(pub usize);

/// Validate a request and reserve the extraction entry point for G.2.
///
/// # Errors
///
/// Invalid requests return [`ExtractError::InvalidRequest`]. XML requests are
/// evaluated against the known-template structural extraction contract.
pub fn extract(
    request: &ExtractRequest<'_>,
) -> Result<ExtractionReport<ExtractionPathSegment, ExtractionSource>, ExtractError> {
    request.validate()?;
    match request.format {
        ExtractFormat::Xml => xml::extract_xml(request)
            .map(|report| map_report(report, ExtractionPathSegment::Xml, ExtractionSource::Xml)),
        ExtractFormat::Json => json::extract_json(request)
            .map(|report| map_report(report, ExtractionPathSegment::Json, ExtractionSource::Json)),
        ExtractFormat::Yaml => yaml::extract_yaml(request)
            .map(|report| map_report(report, ExtractionPathSegment::Yaml, ExtractionSource::Yaml)),
        ExtractFormat::Toml => toml::extract_toml(request)
            .map(|report| map_report(report, ExtractionPathSegment::Toml, ExtractionSource::Toml)),
        ExtractFormat::Raw => raw::extract_raw(request)
            .map(|report| map_report(report, ExtractionPathSegment::Raw, ExtractionSource::Raw)),
    }
}

fn map_report<P, S>(
    report: ExtractionReport<P, S>,
    map_path: impl Fn(P) -> ExtractionPathSegment,
    map_source: impl Fn(S) -> ExtractionSource,
) -> ExtractionReport<ExtractionPathSegment, ExtractionSource> {
    ExtractionReport {
        values: report.values,
        occurrences: report
            .occurrences
            .into_iter()
            .map(|occurrence| ExtractionOccurrence {
                variable: occurrence.variable,
                path: occurrence.path.into_iter().map(&map_path).collect(),
                source: map_source(occurrence.source),
                rendered_text: occurrence.rendered_text,
            })
            .collect(),
        confidence: report.confidence,
        diagnostics: report.diagnostics,
    }
}
