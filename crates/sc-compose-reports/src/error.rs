use sc_composer::{ComposeError, DiagnosticCode};
use std::fmt;

/// A report operation failure with its diagnostic classification.
#[derive(Debug, thiserror::Error)]
pub enum ReportsError {
    /// Invalid report input or configuration.
    #[error(transparent)]
    Usage { detail: ErrorDetail },
    /// A rendering output could not be written.
    #[error(transparent)]
    RenderWrite { detail: ErrorDetail },
    /// A composition operation failed.
    #[error(transparent)]
    Compose(Box<ComposeError>),
}

/// Error context and its original cause.
#[derive(Debug)]
pub struct ErrorDetail {
    context: Option<String>,
    source: Box<dyn std::error::Error + Send + Sync>,
}

impl fmt::Display for ErrorDetail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.context {
            Some(context) => f.write_str(context),
            None => self.source.fmt(f),
        }
    }
}

impl std::error::Error for ErrorDetail {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if self.context.is_some() {
            Some(self.source.as_ref())
        } else {
            self.source.source()
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct MessageError(String);

impl ErrorDetail {
    pub(crate) fn new(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self {
            context: None,
            source: Box::new(source),
        }
    }
    pub(crate) fn message(message: &str) -> Self {
        Self::new(MessageError(message.to_owned()))
    }
    pub(crate) fn context(mut self, context: impl Into<String>) -> Self {
        self.context = Some(context.into());
        self
    }
}
impl ReportsError {
    /// The diagnostic code associated with this failure, when available.
    #[must_use]
    pub fn code(&self) -> Option<DiagnosticCode> {
        match self {
            Self::Usage { .. } => Some(DiagnosticCode::ErrConfigParse),
            Self::RenderWrite { .. } => Some(DiagnosticCode::ErrRenderWrite),
            Self::Compose(error) => error.code(),
        }
    }
    pub(crate) fn config(detail: ErrorDetail) -> Self {
        Self::Usage { detail }
    }
    pub(crate) fn render_write(detail: ErrorDetail) -> Self {
        Self::RenderWrite { detail }
    }
    pub(crate) fn compose(error: ComposeError) -> Self {
        Self::Compose(Box::new(error))
    }
}
