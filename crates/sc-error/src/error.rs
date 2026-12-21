//! The shared error value.

use core::any::Any;
use core::fmt::{self, Display};
use std::error::Error as StdError;
use std::sync::Arc;

use crate::fill::fill_params;
use crate::row::{Class, Code, Severity};

type Source = Arc<dyn StdError + Send + Sync>;

/// The one error value every library returns.
///
/// An `Error` is a [`Code`] row plus its placeholder arguments, an optional
/// source error, and a small set of typed details (one per type). The message and hint are
/// rendered from the row on demand. It is `Send + Sync + 'static` and
/// `Clone` (source and detail are shared, not copied). It has no `PartialEq`:
/// the source and detail are opaque, so compare [`code`](Self::code),
/// [`class`](Self::class) and [`message`](Self::message). `Display` prints
/// the message only; the cause chain is reached through
/// [`std::error::Error::source`] or [`fields`](Self::fields).
#[derive(Clone)]
pub struct Error {
    code: Option<Code>,
    class: Class,
    args: Vec<String>,
    message: String,
    source: Option<Source>,
    details: Vec<Arc<dyn Any + Send + Sync>>,
}

/// Everything an adapter needs to report an [`Error`], read in one call.
#[derive(Debug, Clone)]
pub struct ErrorFields<'a> {
    /// Declared code, or `None` for an uncoded error.
    pub code: Option<Code>,
    /// Effective class (see [`Error::with_class`]).
    pub class: Class,
    /// Row severity; `Severity::Error` for an uncoded error.
    pub severity: Severity,
    /// Rendered message.
    pub message: &'a str,
    /// Rendered hint; empty when the row has none.
    pub hint: String,
    /// The cause chain, nearest cause first.
    pub sources: Vec<&'a (dyn StdError + 'static)>,
}

impl Error {
    /// Builds an error for `code`, binding `args` to the row's placeholders.
    ///
    /// `args` follow [`CodeRow::params`](crate::CodeRow::params) order. A
    /// missing argument renders as `<missing:name>` and an extra one is
    /// ignored; this never panics. Generated constructors make the count a
    /// compile-time fact, so prefer them.
    #[must_use]
    pub fn new(code: Code, args: &[&dyn Display]) -> Self {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        Self {
            code: Some(code),
            class: code.class(),
            message: fill_params(code.message(), code.params(), &args),
            args,
            source: None,
            details: Vec::new(),
        }
    }

    /// Builds an error for a code chosen at run time, filling `{detail}`.
    ///
    /// Meant for rows whose only placeholder is `detail`.
    #[must_use]
    pub fn from_code(code: Code, detail: impl Display) -> Self {
        Self::new(code, &[&detail])
    }

    /// Builds an error that has no code; `code()` is `None`.
    #[must_use]
    pub fn uncoded(class: Class, message: impl Display) -> Self {
        Self {
            code: None,
            class,
            args: Vec::new(),
            message: message.to_string(),
            source: None,
            details: Vec::new(),
        }
    }

    /// Attaches the underlying cause, replacing any earlier one.
    #[must_use]
    pub fn with_source(mut self, source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        let source: Box<dyn StdError + Send + Sync> = source.into();
        self.assert_message_excludes_source(&source.to_string());
        self.source = Some(Arc::from(source));
        self
    }

    /// Attaches a typed detail; one value per type, so the same type replaces.
    ///
    /// Read it back with [`detail`](Self::detail) by naming the same type.
    /// Different types coexist (for example a location and an include chain).
    #[must_use]
    pub fn with_detail<T: Any + Send + Sync>(mut self, detail: T) -> Self {
        self.details.retain(|held| !held.is::<T>());
        self.details.push(Arc::new(detail));
        self
    }

    /// Overrides the class, for a code raised by more than one family.
    #[must_use]
    pub fn with_class(mut self, class: Class) -> Self {
        self.class = class;
        self
    }

    /// Replaces the rendered message; the code, class and hint are kept.
    #[must_use]
    pub fn with_message(mut self, message: impl Display) -> Self {
        self.message = message.to_string();
        if let Some(source) = &self.source {
            self.assert_message_excludes_source(&source.to_string());
        }
        self
    }

    /// A message never repeats its source: printing the chain would show the text twice.
    fn assert_message_excludes_source(&self, source: &str) {
        debug_assert!(
            source.is_empty() || !self.message.contains(source),
            "error message {:?} contains its source text {source:?}",
            self.message
        );
    }

    /// Returns the detail if one of type `T` is attached.
    #[must_use]
    pub fn detail<T: Any>(&self) -> Option<&T> {
        self.details.iter().find_map(|held| held.downcast_ref())
    }

    /// Returns the declared code, or `None` for an uncoded error.
    #[must_use]
    pub fn code(&self) -> Option<Code> {
        self.code
    }

    /// Returns the effective class: the override, else the row's class.
    #[must_use]
    pub fn class(&self) -> Class {
        self.class
    }

    /// Returns the row severity, or `Error` when uncoded.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.code.map_or(Severity::Error, Code::severity)
    }

    /// Returns the message, rendered once when the error was built.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the rendered hint; empty when the row has none or it is uncoded.
    #[must_use]
    pub fn hint(&self) -> String {
        self.code.map_or_else(String::new, |code| {
            fill_params(code.hint(), code.params(), &self.args)
        })
    }

    /// Returns every reportable field at once.
    #[must_use]
    pub fn fields(&self) -> ErrorFields<'_> {
        let mut sources = Vec::new();
        let mut next = StdError::source(self);
        while let Some(cause) = next {
            sources.push(cause);
            next = cause.source();
        }
        ErrorFields {
            code: self.code,
            class: self.class,
            severity: self.severity(),
            message: &self.message,
            hint: self.hint(),
            sources,
        }
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Debug shows the code, class, message and source; args are folded into the
/// message, and the details are opaque (only their count is shown).
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("code", &self.code)
            .field("class", &self.class)
            .field("message", &self.message)
            .field("source", &self.source)
            .field("details", &self.details.len())
            .finish_non_exhaustive()
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_deref()
            .map(|cause| -> &(dyn StdError + 'static) { cause })
    }
}
