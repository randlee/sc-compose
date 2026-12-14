use std::path::PathBuf;

use super::core::{ErrorCore, error_accessors};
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

    /// Return the attempted paths recorded for this failure.
    #[must_use]
    pub fn attempted_paths(&self) -> &[PathBuf] {
        &self.core.details
    }
}

error_accessors!(ResolveError);
