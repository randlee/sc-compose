use std::path::PathBuf;

use super::core::{ErrorCore, error_accessors};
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

    /// Return the include chain captured for the failure.
    #[must_use]
    pub fn include_chain(&self) -> &[PathBuf] {
        &self.core.details
    }
}

error_accessors!(IncludeError);
