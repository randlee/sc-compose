use std::error::Error as StdError;
use std::path::PathBuf;

use super::common::{ErrorCore, impl_error_core};
use crate::diagnostics::DiagnosticCode;

/// Canonical include-processing error family.
#[derive(Debug)]
pub struct IncludeError {
    core: Box<ErrorCore>,
    include_chain: Vec<PathBuf>,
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
            core: Box::new(ErrorCore::new(code, message)),
            include_chain,
        }
    }

    /// Attach an underlying source error.
    #[must_use]
    pub(crate) fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.core.set_source(source);
        self
    }

    /// Return the include chain captured for the failure.
    #[must_use]
    pub fn include_chain(&self) -> &[PathBuf] {
        &self.include_chain
    }
}

impl_error_core!(IncludeError);
