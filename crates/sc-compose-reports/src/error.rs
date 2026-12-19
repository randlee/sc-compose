use sc_composer::{ComposeError, DiagnosticCode};
use std::fmt;

/// A report operation failure with its diagnostic classification.
#[derive(Debug, thiserror::Error)]
pub enum ReportsError {
    /// A report failure; `detail.code` classifies it.
    #[error(transparent)]
    Failed { detail: ErrorDetail },
    /// A composition operation failed.
    #[error(transparent)]
    Compose(Box<ComposeError>),
}

/// Error context, its stable code and its original cause.
#[derive(Debug)]
pub struct ErrorDetail {
    /// Stable diagnostic code of this failure.
    pub code: DiagnosticCode,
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

impl ErrorDetail {
    pub(crate) fn new(source: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self {
            code: DiagnosticCode::ErrConfigParse,
            context: None,
            source: source.into(),
        }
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
            Self::Failed { detail } => Some(detail.code),
            Self::Compose(error) => error.code(),
        }
    }
    pub(crate) fn config(detail: ErrorDetail) -> Self {
        Self::Failed { detail }
    }
    pub(crate) fn render_write(mut detail: ErrorDetail) -> Self {
        detail.code = DiagnosticCode::ErrRenderWrite;
        Self::Failed { detail }
    }
    pub(crate) fn compose(error: ComposeError) -> Self {
        Self::Compose(Box::new(error))
    }
}
