use super::core::{ErrorCore, error_accessors};
use super::recovery::RecoveryHint;
use crate::diagnostics::DiagnosticCode;

/// Canonical configuration and parsing error family.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct ConfigError {
    core: ErrorCore<(), Vec<RecoveryHint>>,
}

impl ConfigError {
    /// Create a new configuration error.
    #[must_use]
    pub(crate) fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            core: ErrorCore::new(code, message, ()),
        }
    }
}

error_accessors!(ConfigError, recovery);
