use std::backtrace::Backtrace;
use std::error::Error as StdError;

use super::core::ErrorCore;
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

    /// Attach an underlying source error.
    #[must_use]
    pub(crate) fn with_source(mut self, source: impl StdError + Send + Sync + 'static) -> Self {
        self.core.source = Some(Box::new(source));
        self
    }

    /// Attach a structured recovery hint.
    #[must_use]
    pub(crate) fn with_recovery_hint(mut self, recovery_hint: RecoveryHint) -> Self {
        self.core.recovery_hints.push(recovery_hint);
        self
    }

    /// Return the stable diagnostic code when one is available.
    #[must_use]
    pub const fn code(&self) -> DiagnosticCode {
        self.core.code
    }

    /// Return structured recovery hints.
    #[must_use]
    pub fn recovery_hints(&self) -> &[RecoveryHint] {
        &self.core.recovery_hints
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
