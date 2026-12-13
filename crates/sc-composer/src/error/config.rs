use std::error::Error as StdError;

use super::common::{ErrorCore, impl_error_core};
use super::recovery::RecoveryHint;
use crate::diagnostics::DiagnosticCode;

/// Canonical configuration and parsing error family.
#[derive(Debug)]
pub struct ConfigError {
    core: Box<ErrorCore>,
}

impl ConfigError {
    /// Create a new configuration error.
    #[must_use]
    pub(crate) fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            core: Box::new(ErrorCore::new(code, message)),
        }
    }

    /// Attach an underlying source error.
    #[must_use]
    pub(crate) fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.core.set_source(source);
        self
    }

    /// Attach a structured recovery hint.
    #[must_use]
    pub(crate) fn with_recovery_hint(mut self, recovery_hint: RecoveryHint) -> Self {
        self.core.push_recovery_hint(recovery_hint);
        self
    }
}

impl_error_core!(ConfigError, hints);
