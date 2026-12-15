//! Error types for the known-template extraction contract.

use crate::messages::PATH_IS_MISSING;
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
    /// Adapter-facing message, preserving the native diagnostic wording.
    #[must_use]
    pub fn message(&self) -> String {
        if let Self::InvalidRequest { message, .. } = self {
            message.clone()
        } else {
            self.diagnostic()
                .map_or_else(|| self.to_string(), |diagnostic| diagnostic.message.clone())
        }
    }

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

    pub(crate) fn unsupported(message: impl Into<String>, recovery: RecoveryHintKind) -> Self {
        Self::unsupported_with_boxed(message.into(), recovery, None)
    }

    pub(crate) fn unsupported_with_source(
        message: impl Into<String>,
        recovery: RecoveryHintKind,
        source: impl Error,
    ) -> Self {
        Self::unsupported_with_boxed(
            message.into(),
            recovery,
            Some(ExtractErrorSource::from_error(&source)),
        )
    }

    fn unsupported_with_boxed(
        message: String,
        recovery: RecoveryHintKind,
        source: Option<ExtractErrorSource>,
    ) -> Self {
        Self::UnsupportedSyntax {
            diagnostic: ExtractionDiagnostic::new(
                DiagnosticCode::ErrExtractUnsupported,
                ExtractionDiagnosticKind::Unsupported,
                message,
                None,
            ),
            recovery_hints: vec![RecoveryHint::new(recovery)],
            source,
        }
    }

    pub(crate) fn malformed(message: impl Into<String>, recovery: RecoveryHintKind) -> Self {
        Self::malformed_with_boxed(message.into(), recovery, None)
    }

    pub(crate) fn malformed_with_source(
        message: impl Into<String>,
        recovery: RecoveryHintKind,
        source: impl Error,
    ) -> Self {
        Self::malformed_with_boxed(
            message.into(),
            recovery,
            Some(ExtractErrorSource::from_error(&source)),
        )
    }

    fn malformed_with_boxed(
        message: String,
        recovery: RecoveryHintKind,
        source: Option<ExtractErrorSource>,
    ) -> Self {
        Self::MalformedXml {
            diagnostic: ExtractionDiagnostic::new(
                DiagnosticCode::ErrExtractMalformed,
                ExtractionDiagnosticKind::Malformed,
                message,
                None,
            ),
            recovery_hints: vec![RecoveryHint::new(recovery)],
            source,
        }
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
        Self::ambiguous(
            message,
            None,
            RecoveryHintKind::DisambiguateOccurrences {
                description: "add static text between adjacent variable expressions".to_owned(),
            },
        )
    }

    pub(crate) fn ambiguous(
        message: impl Into<String>,
        occurrence: Option<super::OccurrenceIndex>,
        recovery: RecoveryHintKind,
    ) -> Self {
        Self::AmbiguousStructure {
            diagnostic: ExtractionDiagnostic::new(
                DiagnosticCode::ErrExtractAmbiguous,
                ExtractionDiagnosticKind::Ambiguous,
                message,
                occurrence,
            ),
            recovery_hints: vec![RecoveryHint::new(recovery)],
            source: None,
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
        match self {
            Self::InvalidRequest { recovery_hints, .. }
            | Self::MalformedXml { recovery_hints, .. }
            | Self::UnsupportedSyntax { recovery_hints, .. }
            | Self::AmbiguousStructure { recovery_hints, .. }
            | Self::FormatError { recovery_hints, .. } => recovery_hints,
        }
    }
}

fn review_configuration(key: &str) -> RecoveryHint {
    RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
        key: key.to_owned(),
    })
}

impl fmt::Display for ExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidRequest { message, .. } => message,
            Self::MalformedXml { diagnostic, .. }
            | Self::UnsupportedSyntax { diagnostic, .. }
            | Self::AmbiguousStructure { diagnostic, .. }
            | Self::FormatError { diagnostic, .. } => &diagnostic.message,
        };
        f.write_str(message)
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
    Depth,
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
    pub(super) code: DiagnosticCode,
    kind: ExtractionDiagnosticKind,
    recovery: Recovery,
    description: &'static str,
}

impl ErrorSpec {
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
    pub(super) name: &'static str,
    pub(super) missing_key_kind: &'static str,
}

impl FormatErrors {
    pub(super) fn shape(&self, path: &str, message: impl Into<String>) -> ExtractError {
        self.shape.error(format!("{} at {path}", message.into()))
    }

    pub(super) fn missing_path(&self, path: &str, key: &str) -> ExtractError {
        self.missing_path.error(crate::fill(
            PATH_IS_MISSING,
            &[&self.name, &path, &self.missing_key_kind, &key],
        ))
    }

    pub(super) fn map_raw_text(
        &self,
        error: super::raw_text::RawTextMatchError,
        path: &str,
    ) -> ExtractError {
        map_raw_text(error, &self.template, &self.shape, Some(path), None)
    }
}

pub(super) fn map_raw_text(
    error: super::raw_text::RawTextMatchError,
    template: &ErrorSpec,
    shape: &ErrorSpec,
    path: Option<&str>,
    ambiguity_hint: Option<&str>,
) -> ExtractError {
    use super::raw_text::{RawTextMatchError, format_diagnostic_message};
    match error {
        RawTextMatchError::InvalidTemplate { span, message } => {
            template.error(format_diagnostic_message(&message, span))
        }
        RawTextMatchError::StaticMismatch { span, message } => {
            let message = format_diagnostic_message(&message, span);
            shape.error(match path {
                Some(path) => format!("{message} at {path}"),
                None => message,
            })
        }
        RawTextMatchError::AmbiguousDelimiter { span, message } => {
            let message = format_diagnostic_message(&message, span);
            if let Some(description) = ambiguity_hint {
                ExtractError::ambiguous(
                    message,
                    None,
                    RecoveryHintKind::DisambiguateOccurrences {
                        description: description.to_owned(),
                    },
                )
            } else {
                ExtractError::ambiguous_delimiter(message)
            }
        }
    }
}

pub(super) struct XmlErrors {
    pub(super) template: ErrorSpec,
    pub(super) shape: ErrorSpec,
    pub(super) input_limit: ErrorSpec,
    pub(super) element: ErrorSpec,
    pub(super) attribute: ErrorSpec,
    pub(super) child: ErrorSpec,
}

mod rows;
pub(in crate::extract) use rows::{
    JSON, RAW_PARSE, RAW_SHAPE, RAW_TEMPLATE, TOML, XML, XML_CONTROL, XML_DELIMITERS, XML_DYNAMIC,
    XML_NAMESPACES, YAML, YAML_ALIAS, YAML_STREAM,
};

#[cfg(test)]
mod tests {
    use super::{ExtractError, RecoveryHintKind};
    use std::error::Error as _;

    #[test]
    fn shared_raw_mapping_preserves_raw_and_xml_contracts() {
        use super::super::raw_text::RawTextMatchError;
        let raw = super::map_raw_text(
            RawTextMatchError::StaticMismatch {
                span: None,
                message: "different".into(),
            },
            &super::RAW_TEMPLATE,
            &super::RAW_SHAPE,
            None,
            None,
        );
        assert_eq!(raw.message(), "different");
        assert_eq!(
            raw.code(),
            crate::DiagnosticCode::ErrExtractRawStaticMismatch
        );
        let xml = super::map_raw_text(
            RawTextMatchError::AmbiguousDelimiter {
                span: None,
                message: "ambiguous".into(),
            },
            &super::XML.template,
            &super::XML.shape,
            Some("$.item[0]"),
            Some("select one XML occurrence path or rename the repeated variable"),
        );
        assert_eq!(xml.code(), crate::DiagnosticCode::ErrExtractAmbiguous);
        assert_eq!(
            xml.recovery_hints()[0].kind,
            RecoveryHintKind::DisambiguateOccurrences {
                description: "select one XML occurrence path or rename the repeated variable"
                    .into(),
            }
        );
    }

    #[test]
    fn adapter_message_keeps_native_wording_without_code_prefix() {
        let hint = RecoveryHintKind::InspectInput {
            description: "input".into(),
        };
        let errors = [
            ExtractError::invalid_request("invalid"),
            ExtractError::unsupported("unsupported", hint.clone()),
            ExtractError::malformed("malformed", hint.clone()),
            ExtractError::ambiguous("ambiguous", None, hint),
        ];
        for (error, expected) in
            errors
                .iter()
                .zip(["invalid", "unsupported", "malformed", "ambiguous"])
        {
            assert_eq!(error.message(), expected);
        }
    }

    #[test]
    fn extract_error_hints_are_supplied_by_caller() {
        let hint = RecoveryHintKind::InspectInput {
            description: "inspect the caller's custom format".to_owned(),
        };
        let errors = [
            ExtractError::unsupported("unsupported", hint.clone()),
            ExtractError::malformed("malformed", hint.clone()),
            ExtractError::ambiguous("ambiguous", None, hint.clone()),
            ExtractError::unsupported_with_source(
                "unsupported source",
                hint.clone(),
                std::io::Error::other("cause"),
            ),
            ExtractError::malformed_with_source(
                "malformed source",
                hint.clone(),
                std::io::Error::other("cause"),
            ),
        ];
        for (error, (message, code)) in errors.iter().zip([
            ("unsupported", "ERR_EXTRACT_UNSUPPORTED"),
            ("malformed", "ERR_EXTRACT_MALFORMED"),
            ("ambiguous", "ERR_EXTRACT_AMBIGUOUS"),
            ("unsupported source", "ERR_EXTRACT_UNSUPPORTED"),
            ("malformed source", "ERR_EXTRACT_MALFORMED"),
        ]) {
            assert_eq!(error.recovery_hints().len(), 1);
            assert_eq!(error.recovery_hints()[0].kind, hint);
            assert_eq!(error.to_string(), message);
            assert_eq!(error.code().as_str(), code);
        }
        for error in &errors[3..] {
            assert_eq!(error.source().unwrap().to_string(), "cause");
        }
    }
}
