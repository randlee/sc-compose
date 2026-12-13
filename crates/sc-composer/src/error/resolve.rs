use std::error::Error as StdError;
use std::path::PathBuf;

use super::common::{ErrorCore, impl_error_core};
use crate::diagnostics::DiagnosticCode;

/// Canonical resolver error family.
#[derive(Debug)]
pub struct ResolveError {
    core: Box<ErrorCore>,
    attempted_paths: Vec<PathBuf>,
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
            core: Box::new(ErrorCore::new(code, message)),
            attempted_paths,
        }
    }

    /// Attach an underlying source error.
    #[must_use]
    pub(crate) fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.core.set_source(source);
        self
    }

    /// Return the attempted paths recorded for this failure.
    #[must_use]
    pub fn attempted_paths(&self) -> &[PathBuf] {
        &self.attempted_paths
    }
}

impl_error_core!(ResolveError);
