use std::backtrace::Backtrace;
use std::error::Error as StdError;
use std::fmt;

use super::display::{BoxedError, write_error_display};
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
        write_error_display(
            f,
            &self.message,
            self.source.as_deref().map(|error| error as &dyn StdError),
            &self.backtrace,
        )
    }
}

impl<M: fmt::Debug, H: fmt::Debug> StdError for ErrorCore<M, H> {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source.as_deref().map(|error| error as &dyn StdError)
    }
}
