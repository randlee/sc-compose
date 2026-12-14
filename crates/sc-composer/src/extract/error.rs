//! Error types for the known-template extraction contract.

use std::error::Error;
use std::fmt;

use crate::diagnostics::DiagnosticCode;
use crate::error::{RecoveryHint, RecoveryHintKind};

use super::{ExtractionDiagnostic, ExtractionDiagnosticKind};

/// Retained display information for a parser or decoder source error.
///
/// Extraction errors retain source text rather than the parser's concrete
/// error type so the public error remains cloneable and comparable while
/// still implementing the standard [`Error::source`] chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractErrorSource {
    message: String,
}

impl ExtractErrorSource {
    fn from_error(error: &impl Error) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

impl fmt::Display for ExtractErrorSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for ExtractErrorSource {}

/// Contract-level failures returned by the extraction API.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtractError {
    /// The request violates an input or report-construction invariant.
    InvalidRequest {
        /// Stable diagnostic code for the invalid request.
        code: DiagnosticCode,
        /// Explanation of the invalid request.
        message: String,
        /// Structured suggestions for correcting the request.
        recovery_hints: Vec<RecoveryHint>,
        /// Retained underlying parser or decoder source, when present.
        source: Option<ExtractErrorSource>,
    },
    /// The rendered input is malformed XML.
    MalformedXml {
        /// Structured evidence for the malformed input.
        diagnostic: ExtractionDiagnostic,
        /// Structured suggestions for correcting the input.
        recovery_hints: Vec<RecoveryHint>,
        /// Retained underlying parser or decoder source, when present.
        source: Option<ExtractErrorSource>,
    },
    /// The template uses syntax outside the reversible contract.
    UnsupportedSyntax {
        /// Structured evidence for the unsupported syntax.
        diagnostic: ExtractionDiagnostic,
        /// Structured suggestions for selecting supported syntax.
        recovery_hints: Vec<RecoveryHint>,
        /// Retained underlying parser or decoder source, when present.
        source: Option<ExtractErrorSource>,
    },
    /// The input cannot be mapped to one unambiguous extraction result.
    AmbiguousStructure {
        /// Structured evidence for the ambiguity.
        diagnostic: ExtractionDiagnostic,
        /// Structured suggestions for disambiguating the result.
        recovery_hints: Vec<RecoveryHint>,
        /// Retained underlying parser or decoder source, when present.
        source: Option<ExtractErrorSource>,
    },
    /// A format-specific policy or structure rule rejected the input.
    FormatError {
        /// Stable format-specific diagnostic.
        diagnostic: ExtractionDiagnostic,
        /// Structured suggestions for correcting the input.
        recovery_hints: Vec<RecoveryHint>,
        /// Retained underlying parser or decoder source, when present.
        source: Option<ExtractErrorSource>,
    },
}

impl ExtractError {
    pub(crate) fn invalid_request(message: impl Into<String>) -> Self {
        Self::InvalidRequest {
            code: DiagnosticCode::ErrExtractInvalidRequest,
            message: message.into(),
            recovery_hints: vec![review_configuration(
                "extraction request sources and filters",
            )],
            source: None,
        }
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::unsupported_with_boxed(message.into(), None)
    }

    pub(crate) fn unsupported_with_source(message: impl Into<String>, source: impl Error) -> Self {
        Self::unsupported_with_boxed(
            message.into(),
            Some(ExtractErrorSource::from_error(&source)),
        )
    }

    fn unsupported_with_boxed(message: String, source: Option<ExtractErrorSource>) -> Self {
        Self::UnsupportedSyntax {
            diagnostic: ExtractionDiagnostic::new(
                DiagnosticCode::ErrExtractUnsupported,
                ExtractionDiagnosticKind::Unsupported,
                message,
                None,
            ),
            recovery_hints: vec![RecoveryHint::new(RecoveryHintKind::UnsupportedConstruct {
                description:
                    "replace it with supported XML scalar placeholders and static structure"
                        .to_owned(),
            })],
            source,
        }
    }

    pub(crate) fn malformed(message: impl Into<String>) -> Self {
        Self::malformed_with_boxed(message.into(), None)
    }

    pub(crate) fn malformed_with_source(message: impl Into<String>, source: impl Error) -> Self {
        Self::malformed_with_boxed(
            message.into(),
            Some(ExtractErrorSource::from_error(&source)),
        )
    }

    fn malformed_with_boxed(message: String, source: Option<ExtractErrorSource>) -> Self {
        Self::MalformedXml {
            diagnostic: ExtractionDiagnostic::new(
                DiagnosticCode::ErrExtractMalformed,
                ExtractionDiagnosticKind::Malformed,
                message,
                None,
            ),
            recovery_hints: vec![RecoveryHint::new(RecoveryHintKind::InspectInput {
                description: "inspect the rendered XML for well-formed elements and entities"
                    .to_owned(),
            })],
            source,
        }
    }

    pub(crate) fn ambiguous(
        message: impl Into<String>,
        occurrence: Option<super::OccurrenceIndex>,
    ) -> Self {
        Self::ambiguous_with_hint(
            message,
            occurrence,
            "select one XML occurrence path or rename the repeated variable",
        )
    }

    pub(crate) fn format_error(
        code: DiagnosticCode,
        kind: ExtractionDiagnosticKind,
        message: impl Into<String>,
        recovery: RecoveryHintKind,
    ) -> Self {
        Self::FormatError {
            diagnostic: ExtractionDiagnostic::new(code, kind, message, None),
            recovery_hints: vec![RecoveryHint::new(recovery)],
            source: None,
        }
    }

    pub(crate) fn format_error_with_source(
        code: DiagnosticCode,
        kind: ExtractionDiagnosticKind,
        message: impl Into<String>,
        recovery: RecoveryHintKind,
        source: impl Error,
    ) -> Self {
        Self::FormatError {
            diagnostic: ExtractionDiagnostic::new(code, kind, message, None),
            recovery_hints: vec![RecoveryHint::new(recovery)],
            source: Some(ExtractErrorSource::from_error(&source)),
        }
    }

    pub(crate) fn ambiguous_delimiter(message: impl Into<String>) -> Self {
        Self::ambiguous_with_hint(
            message,
            None,
            "add static text between adjacent variable expressions",
        )
    }

    fn ambiguous_with_hint(
        message: impl Into<String>,
        occurrence: Option<super::OccurrenceIndex>,
        description: &str,
    ) -> Self {
        Self::AmbiguousStructure {
            diagnostic: ExtractionDiagnostic::new(
                DiagnosticCode::ErrExtractAmbiguous,
                ExtractionDiagnosticKind::Ambiguous,
                message,
                occurrence,
            ),
            recovery_hints: vec![RecoveryHint::new(
                RecoveryHintKind::DisambiguateOccurrences {
                    description: description.to_owned(),
                },
            )],
            source: None,
        }
    }

    fn recovery_hints_for(&self) -> &[RecoveryHint] {
        match self {
            Self::InvalidRequest { recovery_hints, .. }
            | Self::MalformedXml { recovery_hints, .. }
            | Self::UnsupportedSyntax { recovery_hints, .. }
            | Self::AmbiguousStructure { recovery_hints, .. }
            | Self::FormatError { recovery_hints, .. } => recovery_hints,
        }
    }

    /// Return the stable diagnostic code associated with this error.
    #[must_use]
    pub const fn code(&self) -> DiagnosticCode {
        match self {
            Self::InvalidRequest { code, .. } => *code,
            Self::MalformedXml { diagnostic, .. }
            | Self::UnsupportedSyntax { diagnostic, .. }
            | Self::AmbiguousStructure { diagnostic, .. }
            | Self::FormatError { diagnostic, .. } => diagnostic.code,
        }
    }

    /// Return the structured diagnostic carried by this error, when present.
    #[must_use]
    pub fn diagnostic(&self) -> Option<&ExtractionDiagnostic> {
        match self {
            Self::InvalidRequest { .. } => None,
            Self::MalformedXml { diagnostic, .. }
            | Self::UnsupportedSyntax { diagnostic, .. }
            | Self::AmbiguousStructure { diagnostic, .. }
            | Self::FormatError { diagnostic, .. } => Some(diagnostic),
        }
    }

    /// Return structured recovery hints for this error.
    #[must_use]
    pub fn recovery_hints(&self) -> &[RecoveryHint] {
        self.recovery_hints_for()
    }
}

fn review_configuration(key: &str) -> RecoveryHint {
    RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
        key: key.to_owned(),
    })
}

impl fmt::Display for ExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest { message, .. } => {
                write!(f, "invalid extraction request: {message}")
            }
            Self::MalformedXml { diagnostic, .. }
            | Self::UnsupportedSyntax { diagnostic, .. }
            | Self::AmbiguousStructure { diagnostic, .. }
            | Self::FormatError { diagnostic, .. } => {
                write!(f, "{}: {}", diagnostic.code.as_str(), diagnostic.message)?;
                if let Some(source) = self.source() {
                    write!(f, " (caused by: {source})")?;
                }
                Ok(())
            }
        }
    }
}

impl Error for ExtractError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let source = match self {
            Self::InvalidRequest { source, .. }
            | Self::MalformedXml { source, .. }
            | Self::UnsupportedSyntax { source, .. }
            | Self::AmbiguousStructure { source, .. }
            | Self::FormatError { source, .. } => source.as_ref(),
        }?;
        Some(source)
    }
}

#[derive(Clone, Copy)]
pub(super) enum DecodeFailure {
    // YAML seed errors were path-prefixed and used the adapter fallback on develop.
    LegacyYamlDepth,
    LegacyYamlNestedDuplicate,
    Duplicate,
}

// Format data stays separate from the constructors so codes and recovery text
// do not require a new constructor implementation for every extraction format.
enum Recovery {
    UnsupportedConstruct,
    InspectInput,
    DisambiguateOccurrences,
}

pub(super) struct ErrorSpec {
    code: DiagnosticCode,
    kind: ExtractionDiagnosticKind,
    recovery: Recovery,
    description: &'static str,
}

impl ErrorSpec {
    const fn new(
        code: DiagnosticCode,
        kind: ExtractionDiagnosticKind,
        recovery: Recovery,
        description: &'static str,
    ) -> Self {
        Self {
            code,
            kind,
            recovery,
            description,
        }
    }

    fn recovery_hint(&self) -> RecoveryHintKind {
        let description = self.description.to_owned();
        match self.recovery {
            Recovery::UnsupportedConstruct => {
                RecoveryHintKind::UnsupportedConstruct { description }
            }
            Recovery::InspectInput => RecoveryHintKind::InspectInput { description },
            Recovery::DisambiguateOccurrences => {
                RecoveryHintKind::DisambiguateOccurrences { description }
            }
        }
    }

    pub(super) fn error(&self, message: impl Into<String>) -> ExtractError {
        ExtractError::format_error(self.code, self.kind, message, self.recovery_hint())
    }

    pub(super) fn with_source(
        &self,
        message: impl Into<String>,
        source: impl Error,
    ) -> ExtractError {
        ExtractError::format_error_with_source(
            self.code,
            self.kind,
            message,
            self.recovery_hint(),
            source,
        )
    }
}

pub(super) struct FormatErrors {
    pub(super) template: ErrorSpec,
    pub(super) malformed: ErrorSpec,
    pub(super) duplicate: ErrorSpec,
    pub(super) value: ErrorSpec,
    shape: ErrorSpec,
    missing_path: ErrorSpec,
    pub(super) ambiguity: ErrorSpec,
    pub(super) input_limit: ErrorSpec,
    name: &'static str,
    missing_key_kind: &'static str,
}

impl FormatErrors {
    pub(super) fn shape(&self, path: &str, message: impl Into<String>) -> ExtractError {
        self.shape.error(format!("{} at {path}", message.into()))
    }

    pub(super) fn missing_path(&self, path: &str, key: &str) -> ExtractError {
        self.missing_path.error(format!(
            "{} path {path} is missing {} key {key}",
            self.name, self.missing_key_kind
        ))
    }

    pub(super) fn map_raw_text(
        &self,
        error: super::raw_text::RawTextMatchError,
        path: &str,
    ) -> ExtractError {
        use super::raw_text::{RawTextMatchError, format_diagnostic_message};
        match error {
            RawTextMatchError::InvalidTemplate { span, message } => self
                .template
                .error(format_diagnostic_message(&message, span)),
            RawTextMatchError::StaticMismatch { span, message } => {
                self.shape(path, format_diagnostic_message(&message, span))
            }
            RawTextMatchError::AmbiguousDelimiter { span, message } => self
                .ambiguity
                .error(format_diagnostic_message(&message, span)),
        }
    }
}

pub(super) struct XmlErrors {
    pub(super) template: ErrorSpec,
    pub(super) shape: ErrorSpec,
    pub(super) input_limit: ErrorSpec,
}

pub(super) const JSON: FormatErrors = FormatErrors {
    template: ErrorSpec::new(
        DiagnosticCode::ErrExtractTemplateUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "use known-template JSON string values with scalar placeholders",
    ),
    malformed: ErrorSpec::new(
        DiagnosticCode::ErrExtractJsonMalformed,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "inspect the rendered JSON for one well-formed value",
    ),
    duplicate: ErrorSpec::new(
        DiagnosticCode::ErrExtractJsonDuplicateKey,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "remove duplicate JSON object keys",
    ),
    value: ErrorSpec::new(
        DiagnosticCode::ErrExtractJsonValueUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "put placeholders in JSON string values rather than keys or typed values",
    ),
    shape: ErrorSpec::new(
        DiagnosticCode::ErrExtractJsonShapeMismatch,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::InspectInput,
        "restore the rendered JSON object, array, and static-value shape",
    ),
    missing_path: ErrorSpec::new(
        DiagnosticCode::ErrExtractJsonPathMissing,
        ExtractionDiagnosticKind::NotObserved,
        Recovery::InspectInput,
        "render the object key required by the known JSON template",
    ),
    ambiguity: ErrorSpec::new(
        DiagnosticCode::ErrExtractJsonAmbiguous,
        ExtractionDiagnosticKind::Ambiguous,
        Recovery::DisambiguateOccurrences,
        "add static delimiters or use distinct JSON occurrence paths",
    ),
    input_limit: ErrorSpec::new(
        DiagnosticCode::ErrExtractInputLimit,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "reduce JSON input size, nesting depth, or occurrence count",
    ),
    name: "JSON",
    missing_key_kind: "object",
};

pub(super) const YAML: FormatErrors = FormatErrors {
    template: ErrorSpec::new(
        DiagnosticCode::ErrExtractTemplateUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "use known-template YAML string scalars with scalar placeholders",
    ),
    malformed: ErrorSpec::new(
        DiagnosticCode::ErrExtractYamlMalformed,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "inspect the rendered YAML for one well-formed document",
    ),
    duplicate: ErrorSpec::new(
        DiagnosticCode::ErrExtractYamlDuplicateKey,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "remove duplicate YAML mapping keys",
    ),
    value: ErrorSpec::new(
        DiagnosticCode::ErrExtractYamlValueUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "put placeholders in YAML string scalar values rather than keys or typed values",
    ),
    shape: ErrorSpec::new(
        DiagnosticCode::ErrExtractYamlShapeMismatch,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::InspectInput,
        "restore the rendered YAML mapping, sequence, and static-value shape",
    ),
    missing_path: ErrorSpec::new(
        DiagnosticCode::ErrExtractYamlPathMissing,
        ExtractionDiagnosticKind::NotObserved,
        Recovery::InspectInput,
        "render the mapping key required by the known YAML template",
    ),
    ambiguity: ErrorSpec::new(
        DiagnosticCode::ErrExtractYamlAmbiguous,
        ExtractionDiagnosticKind::Ambiguous,
        Recovery::DisambiguateOccurrences,
        "add static delimiters or use distinct YAML occurrence paths",
    ),
    input_limit: ErrorSpec::new(
        DiagnosticCode::ErrExtractInputLimit,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "reduce YAML input size, nesting depth, or occurrence count",
    ),
    name: "YAML",
    missing_key_kind: "mapping",
};

pub(super) const TOML: FormatErrors = FormatErrors {
    template: ErrorSpec::new(
        DiagnosticCode::ErrExtractTemplateUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "use known-template TOML string values with scalar placeholders",
    ),
    malformed: ErrorSpec::new(
        DiagnosticCode::ErrExtractTomlMalformed,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "inspect the rendered TOML for one well-formed document",
    ),
    duplicate: ErrorSpec::new(
        DiagnosticCode::ErrExtractTomlDuplicateKey,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "remove duplicate TOML keys or table declarations",
    ),
    value: ErrorSpec::new(
        DiagnosticCode::ErrExtractTomlValueUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "put placeholders in TOML basic or literal string values rather than keys or typed values",
    ),
    shape: ErrorSpec::new(
        DiagnosticCode::ErrExtractTomlShapeMismatch,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::InspectInput,
        "restore the rendered TOML table, array, and static-value shape",
    ),
    missing_path: ErrorSpec::new(
        DiagnosticCode::ErrExtractTomlPathMissing,
        ExtractionDiagnosticKind::NotObserved,
        Recovery::InspectInput,
        "render the table or value key required by the known TOML template",
    ),
    ambiguity: ErrorSpec::new(
        DiagnosticCode::ErrExtractTomlAmbiguous,
        ExtractionDiagnosticKind::Ambiguous,
        Recovery::DisambiguateOccurrences,
        "add static delimiters or use distinct TOML occurrence paths",
    ),
    input_limit: ErrorSpec::new(
        DiagnosticCode::ErrExtractInputLimit,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "reduce TOML input size, nesting depth, or occurrence count",
    ),
    name: "TOML",
    missing_key_kind: "table",
};

pub(super) const XML: XmlErrors = XmlErrors {
    template: ErrorSpec::new(
        DiagnosticCode::ErrExtractTemplateUnsupported,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::UnsupportedConstruct,
        "use supported scalar XML placeholders",
    ),
    shape: ErrorSpec::new(
        DiagnosticCode::ErrExtractXmlStaticMismatch,
        ExtractionDiagnosticKind::Unsupported,
        Recovery::InspectInput,
        "align rendered XML static content with the known template",
    ),
    input_limit: ErrorSpec::new(
        DiagnosticCode::ErrExtractInputLimit,
        ExtractionDiagnosticKind::Malformed,
        Recovery::InspectInput,
        "reduce XML input size, nesting depth, or occurrence count",
    ),
};
