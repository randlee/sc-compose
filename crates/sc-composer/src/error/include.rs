use std::backtrace::Backtrace;
use std::error::Error as StdError;
use std::path::PathBuf;

use super::core::ErrorCore;
use crate::diagnostics::DiagnosticCode;

/// Canonical include-processing error family.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct IncludeError {
    core: ErrorCore<Vec<PathBuf>>,
}

impl IncludeError {
    /// Create a new include error.
    #[must_use]
    pub(crate) fn new(
        code: DiagnosticCode,
        message: impl Into<String>,
        include_chain: Vec<PathBuf>,
    ) -> Self {
        Self {
            core: ErrorCore::new(code, message, include_chain),
        }
    }

    /// Attach an underlying source error.
    #[must_use]
    pub(crate) fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.core.source = Some(Box::new(source));
        self
    }

    /// Return the stable diagnostic code when one is available.
    #[must_use]
    pub const fn code(&self) -> DiagnosticCode {
        self.core.code
    }

    /// Return the include chain captured for the failure.
    #[must_use]
    pub fn include_chain(&self) -> &[PathBuf] {
        &self.core.details
    }

    /// Return the human-readable message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.core.message
    }

    /// Return the captured backtrace.
    pub const fn backtrace(&self) -> &Backtrace {
        &self.core.backtrace
    }
}
