//! Private shared storage and behavior for the canonical error families.

use std::backtrace::Backtrace;
use std::error::Error;
use std::fmt;

use super::display::{BoxedError, write_error_display};
use super::recovery::RecoveryHint;
use crate::DiagnosticCode;

#[derive(Debug)]
pub(super) struct ErrorCore {
    code: DiagnosticCode,
    message: String,
    recovery_hints: Vec<RecoveryHint>,
    source: Option<BoxedError>,
    backtrace: Backtrace,
}

impl ErrorCore {
    pub(super) fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            recovery_hints: Vec::new(),
            source: None,
            backtrace: Backtrace::capture(),
        }
    }

    pub(super) fn set_source(&mut self, source: impl Error + Send + Sync + 'static) {
        self.source = Some(Box::new(source));
    }

    pub(super) fn push_recovery_hint(&mut self, hint: RecoveryHint) {
        self.recovery_hints.push(hint);
    }

    pub(super) const fn code(&self) -> DiagnosticCode {
        self.code
    }
    pub(super) fn message(&self) -> &str {
        &self.message
    }
    pub(super) fn recovery_hints(&self) -> &[RecoveryHint] {
        &self.recovery_hints
    }
    pub(super) const fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }
}

impl fmt::Display for ErrorCore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_error_display(f, &self.message, self.source(), &self.backtrace)
    }
}

impl Error for ErrorCore {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|error| error as &(dyn Error + 'static))
    }
}

// Keep the public wrappers explicit while sharing their unchanged forwarding
// surface. The private core is never exposed through Deref or the source chain.
macro_rules! impl_error_core {
    ($ty:ty, hints) => {
        impl_error_core!($ty);
        impl $ty {
            /// Return structured recovery hints.
            #[must_use]
            pub fn recovery_hints(&self) -> &[super::recovery::RecoveryHint] {
                self.core.recovery_hints()
            }
        }
    };
    ($ty:ty) => {
        impl $ty {
            /// Return the stable diagnostic code when one is available.
            #[must_use]
            pub const fn code(&self) -> crate::DiagnosticCode {
                self.core.code()
            }
            /// Return the human-readable message.
            #[must_use]
            pub fn message(&self) -> &str {
                self.core.message()
            }
            /// Return the captured backtrace.
            pub const fn backtrace(&self) -> &std::backtrace::Backtrace {
                self.core.backtrace()
            }
        }
        impl std::fmt::Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.core, f)
            }
        }
        impl std::error::Error for $ty {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                std::error::Error::source(&self.core)
            }
        }
    };
}
pub(super) use impl_error_core;
