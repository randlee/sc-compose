use std::backtrace::Backtrace;
use std::error::Error as StdError;
use std::path::PathBuf;

use super::core::ErrorCore;
use crate::diagnostics::DiagnosticCode;

/// Canonical resolver error family.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct ResolveError {
    core: ErrorCore<Vec<PathBuf>>,
}

impl ResolveError {
    /// Create a new resolver error without an underlying source.
    #[must_use]
    pub(crate) fn new(
        code: DiagnosticCode,
        message: impl Into<String>,
        attempted_paths: Vec<PathBuf>,
    ) -> Self {
        Self {
            core: ErrorCore::new(code, message, attempted_paths),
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

    /// Return the attempted paths recorded for this failure.
    #[must_use]
    pub fn attempted_paths(&self) -> &[PathBuf] {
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
