use sc_composer::{ComposeError, DiagnosticCode};
use std::fmt;

/// A report operation failure with its diagnostic classification.
#[derive(Debug)]
pub enum ReportsError {
    /// Invalid report input or configuration.
    Usage {
        code: DiagnosticCode,
        detail: ErrorDetail,
    },
    /// A rendering output could not be written.
    RenderWrite { detail: ErrorDetail },
    /// A composition operation failed.
    Compose(Box<ComposeError>),
}

impl fmt::Display for ReportsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage { detail, .. } | Self::RenderWrite { detail } => detail.fmt(f),
            Self::Compose(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ReportsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Usage { detail, .. } | Self::RenderWrite { detail } => {
                Some(detail.source.as_ref())
            }
            Self::Compose(error) => Some(error.as_ref()),
        }
    }
}

/// Error context and its original cause.
#[derive(Debug, thiserror::Error)]
#[error("{context}")]
pub struct ErrorDetail {
    context: String,
    #[source]
    source: Box<dyn std::error::Error + Send + Sync>,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct MessageError(String);

impl ErrorDetail {
    pub(crate) fn new(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self {
            context: source.to_string(),
            source: Box::new(source),
        }
    }
    pub(crate) fn message(message: &str) -> Self {
        Self::new(MessageError(message.to_owned()))
    }
    pub(crate) fn context(mut self, context: impl Into<String>) -> Self {
        self.context = format!("{}: {}", context.into(), self.source);
        self
    }
}
impl ReportsError {
    /// The diagnostic code associated with this failure, when available.
    #[must_use]
    pub fn code(&self) -> Option<DiagnosticCode> {
        match self {
            Self::Usage { code, .. } => Some(*code),
            Self::RenderWrite { .. } => Some(DiagnosticCode::ErrRenderWrite),
            Self::Compose(error) => error.code(),
        }
    }
    pub(crate) fn config(detail: ErrorDetail) -> Self {
        Self::usage_with_code(detail, DiagnosticCode::ErrConfigParse)
    }
    pub(crate) fn usage_with_code(detail: ErrorDetail, code: DiagnosticCode) -> Self {
        Self::Usage { code, detail }
    }
    pub(crate) fn render_write(detail: ErrorDetail) -> Self {
        Self::RenderWrite { detail }
    }
    pub(crate) fn compose(error: ComposeError) -> Self {
        Self::Compose(Box::new(error))
    }
}
