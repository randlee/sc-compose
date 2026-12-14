use std::backtrace::Backtrace;
use std::error::Error as StdError;
use std::fmt;

use super::display::BoxedError;
use crate::DiagnosticCode;

#[derive(Debug)]
pub(super) struct ErrorCore<M = (), H = ()> {
    pub(super) code: DiagnosticCode,
    pub(super) message: String,
    pub(super) recovery_hints: H,
    pub(super) source: Option<BoxedError>,
    pub(super) backtrace: Backtrace,
    pub(super) details: M,
}

impl<M, H: Default> ErrorCore<M, H> {
    pub(super) fn new(code: DiagnosticCode, message: impl Into<String>, details: M) -> Self {
        Self {
            code,
            message: message.into(),
            recovery_hints: H::default(),
            source: None,
            backtrace: Backtrace::capture(),
            details,
        }
    }
}

impl<M, H> fmt::Display for ErrorCore<M, H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl<M: fmt::Debug, H: fmt::Debug> StdError for ErrorCore<M, H> {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source.as_deref().map(|error| error as &dyn StdError)
    }
}

macro_rules! error_accessors {
    ($family:ty) => {
        error_accessors!(@common $family);
        impl $family {
            /// Attach an underlying source error.
            #[must_use]
            pub(crate) fn with_source(mut self, source: impl ::std::error::Error + Send + Sync + 'static) -> Self {
                self.core.source = Some(Box::new(source));
                self
            }
        }
    };
    ($family:ty, recovery) => {
        error_accessors!($family);
        error_accessors!(@recovery $family);
    };
    ($family:ty, validation) => {
        error_accessors!(@common $family);
        error_accessors!(@recovery $family);
    };
    (@common $family:ty) => {
        impl $family {
            /// Return the stable diagnostic code when one is available.
            #[must_use]
            pub const fn code(&self) -> $crate::DiagnosticCode {
                self.core.code
            }

            /// Return the human-readable message.
            #[must_use]
            pub fn message(&self) -> &str {
                &self.core.message
            }

            /// Return the captured backtrace.
            pub const fn backtrace(&self) -> &::std::backtrace::Backtrace {
                &self.core.backtrace
            }
        }
    };
    (@recovery $family:ty) => {
        impl $family {
            /// Attach a structured recovery hint.
            #[must_use]
            pub(crate) fn with_recovery_hint(mut self, recovery_hint: $crate::error::RecoveryHint) -> Self {
                self.core.recovery_hints.push(recovery_hint);
                self
            }

            /// Return structured recovery hints.
            #[must_use]
            pub fn recovery_hints(&self) -> &[$crate::error::RecoveryHint] {
                &self.core.recovery_hints
            }
        }
    };
}

pub(super) use error_accessors;
