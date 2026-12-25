//! The shared error value.

use crate::arg::Arg;
use crate::field::quote;
use crate::{Detail, Field, standard};
use core::any::Any;
use core::fmt::{self, Display};
use std::error::Error as StdError;
use std::path::Path;
use std::sync::Arc;

use crate::fill::{expand, is_literal};
use crate::row::{Class, Code, Severity};
use std::borrow::Cow;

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
///
/// On 64-bit targets it is at most 64 bytes. Creating, cloning and dropping an
/// error with up to two typed parameters and nothing attached never allocates,
/// nor does reading its code, class or severity, or writing its message.
#[derive(Clone)]
pub struct Error {
    code: Code,
    inline: [Option<Arg>; 2],
    context: Option<Box<Context>>,
}

#[derive(Clone, Default)]
struct Context {
    /// Arguments after the two inline ones.
    args: Vec<Arg>,
    class: Option<Class>,
    message: Option<String>,
    source: Option<Source>,
    details: Vec<Entry>,
    hints: Vec<String>,
}

#[derive(Clone)]
struct Entry {
    key: &'static str,
    value: Field,
    typed: Option<Arc<dyn Detail>>,
}

/// One cause link; nested shared errors carry the rest of their own chain.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Cause {
    /// Owned facts and a complete nested document; traversal stops at this link.
    Error {
        /// Nested declared code.
        code: Code,
        /// Nested effective class.
        class: Class,
        /// Nested occurrence message.
        message: String,
        /// Complete nested JSON document, embedded unchanged.
        document: String,
    },
    /// An I/O failure, retaining its kind and optional operating-system code.
    Io {
        /// Source message.
        message: String,
        /// Debug spelling of the I/O kind.
        kind: String,
        /// Operating-system code, absent for a synthetic I/O failure.
        os_error: Option<i32>,
    },
    /// A source with no additional known structure.
    Other {
        /// Source message.
        message: String,
    },
}

/// Everything an adapter needs to report an [`Error`], read in one call.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ErrorFields<'a> {
    /// Declared code.
    pub code: Code,
    /// Effective class, including an explicit override.
    pub class: Class,
    /// Declared severity.
    pub severity: Severity,
    /// Rendered occurrence message.
    pub message: Cow<'a, str>,
    /// Occurrence hints in attachment order, followed by the row hint.
    pub hints: Vec<String>,
    /// Structured details in first-insertion order.
    pub details: Vec<(&'static str, Field)>,
    /// Nearest-first cause links.
    pub cause: Vec<Cause>,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Error>() <= 64,
    "`Error` promises 64 bytes at most"
);

impl Error {
    /// Builds an error for `code`, binding `args` to the row's placeholders in order.
    ///
    /// The first two arguments are stored inline; typed ones then allocate nothing.
    /// An argument made with `Arg::from` also appears in the details; one made
    /// with [`Arg::display`] does not.
    #[must_use]
    pub fn new(code: Code, args: impl IntoIterator<Item = Arg>) -> Self {
        let mut args = args.into_iter();
        let mut error = Self {
            code,
            inline: [args.next(), args.next()],
            context: None,
        };
        let more: Vec<_> = args.collect();
        if !more.is_empty() {
            error.context().args = more;
        }
        error
    }

    /// Builds an error for a code chosen at run time, filling `{detail}`.
    #[must_use]
    pub fn from_code(code: Code, detail: impl Display) -> Self {
        Self::new(code, [Arg::display(detail)])
    }

    /// Every argument with its parameter name.
    fn args(&self) -> impl Iterator<Item = (&'static str, &Arg)> {
        let more = self.context.iter().flat_map(|context| &context.args);
        let args = self.inline.iter().flatten().chain(more);
        self.code.params().iter().copied().zip(args)
    }

    fn context(&mut self) -> &mut Context {
        self.context.get_or_insert_default()
    }

    fn write_template(&self, out: &mut dyn fmt::Write, template: &str) -> fmt::Result {
        expand(out, template, |name| {
            let (_, arg) = self.args().find(|(param, _)| *param == name)?;
            Some(arg)
        })
    }

    /// Builds a standard internal failure.
    #[must_use]
    pub fn internal(detail: impl Display) -> Self {
        standard::err_internal(detail)
    }

    /// Converts a caught panic payload, preserving string payload text.
    #[must_use]
    pub fn from_panic(payload: &(dyn Any + Send)) -> Self {
        let text = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("non-string panic");
        Self::internal(text)
    }

    /// Builds an argument failure with actionable structured input values.
    #[must_use]
    pub fn argument(name: &str, expected: impl Display, given: impl Display) -> Self {
        let (expected, given) = (expected.to_string(), given.to_string());
        standard::err_argument(name, &expected, &given).with_field(
            "argument",
            Field::Object(vec![
                ("name".into(), name.into()),
                ("expected".into(), expected.into()),
                ("given".into(), given.into()),
            ]),
        )
    }

    /// Builds a standard usage failure.
    #[must_use]
    pub fn usage(detail: impl Display) -> Self {
        standard::err_usage(detail)
    }

    /// Builds an I/O failure that always names its path and retains its source.
    ///
    /// A bare I/O failure cannot be converted without its path:
    /// ```compile_fail,E0277
    /// fn read() -> Result<Vec<u8>, sc_error::Error> {
    ///     Ok(std::fs::read("input")?)
    /// }
    /// ```
    #[must_use]
    pub fn io(path: &Path, source: std::io::Error) -> Self {
        standard::err_io(format!("failed to access {}", path.display()))
            .with_field("path", path)
            .with_source(source)
    }

    /// Appends an occurrence hint; the row hint remains last when read.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Display) -> Self {
        self.context().hints.push(hint.to_string());
        self
    }

    /// Sets a structured field, replacing the same key in its original position.
    #[must_use]
    pub fn with_field(mut self, key: &'static str, value: impl Into<Field>) -> Self {
        self.set_entry(Entry {
            key,
            value: value.into(),
            typed: None,
        });
        self
    }

    fn set_entry(&mut self, entry: Entry) {
        let details = &mut self.context().details;
        if let Some(held) = details.iter_mut().find(|held| held.key == entry.key) {
            *held = entry;
        } else {
            details.push(entry);
        }
    }

    /// Attaches the underlying cause, replacing any earlier one.
    ///
    /// # Panics
    ///
    /// In builds with debug assertions, panics if the message contains the text of source.
    /// Printing the chain would show that text twice. Release builds do not check.
    #[must_use]
    pub fn with_source(mut self, source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        let source: Box<dyn StdError + Send + Sync> = source.into();
        self.assert_message_excludes_source(&source.to_string());
        self.context().source = Some(Arc::from(source));
        self
    }

    /// Attaches a typed detail; one value per type, so the same type replaces.
    ///
    /// Read it back with [`detail`](Self::detail) by naming the same type.
    /// Different types coexist (for example a location and an include chain).
    #[must_use]
    pub fn with_detail<T: Detail>(mut self, detail: T) -> Self {
        let (key, value) = detail.field();
        self.context().details.retain(|held| {
            held.key == key
                || !held
                    .typed
                    .as_ref()
                    .is_some_and(|typed| (typed.as_ref() as &dyn Any).is::<T>())
        });
        self.set_entry(Entry {
            key,
            value,
            typed: Some(Arc::new(detail)),
        });
        self
    }

    /// Overrides the class, for a code raised by more than one family.
    #[must_use]
    pub fn with_class(mut self, class: Class) -> Self {
        self.context().class = Some(class);
        self
    }

    /// Replaces the rendered message; the code, class and hint are kept.
    ///
    /// # Panics
    ///
    /// In builds with debug assertions, panics if the new message contains the text of the attached
    /// source.
    #[must_use]
    pub fn with_message(mut self, message: impl Display) -> Self {
        self.context().message = Some(message.to_string());
        if let Some(source) = StdError::source(&self) {
            self.assert_message_excludes_source(&source.to_string());
        }
        self
    }

    /// A message never repeats its source: printing the chain would show the text twice.
    fn assert_message_excludes_source(&self, source: &str) {
        debug_assert!(
            source.is_empty() || !self.message().contains(source),
            "error message {:?} contains its source text {source:?}",
            self.message()
        );
    }

    /// Returns the detail if one of type `T` is attached.
    #[must_use]
    pub fn detail<T: Any>(&self) -> Option<&T> {
        self.context
            .as_deref()?
            .details
            .iter()
            .filter_map(|held| held.typed.as_deref())
            .find_map(|held| (held as &dyn Any).downcast_ref())
    }

    /// Returns the declared code.
    #[must_use]
    pub fn code(&self) -> Code {
        self.code
    }

    /// Returns the effective class: the override, else the row's class.
    #[must_use]
    pub fn class(&self) -> Class {
        self.context
            .as_deref()
            .and_then(|context| context.class)
            .unwrap_or(self.code.class())
    }

    /// Returns the row severity.
    #[must_use]
    pub fn severity(&self) -> Severity {
        self.code.severity()
    }

    /// Returns the message, rendered now; a row without placeholders borrows its template.
    #[must_use]
    pub fn message(&self) -> Cow<'_, str> {
        if let Some(message) = self.replaced_message() {
            return Cow::Borrowed(message);
        }
        let template = self.code.message();
        if is_literal(template) {
            return Cow::Borrowed(template);
        }
        Cow::Owned(self.to_string())
    }

    fn replaced_message(&self) -> Option<&str> {
        self.context.as_deref()?.message.as_deref()
    }

    /// Returns every reportable field at once.
    #[must_use]
    pub fn fields(&self) -> ErrorFields<'_> {
        let mut cause = Vec::new();
        let mut next = StdError::source(self);
        while let Some(source) = next {
            if let Some(error) = source.downcast_ref::<Self>() {
                cause.push(Cause::Error {
                    code: error.code(),
                    class: error.class(),
                    message: error.message().into_owned(),
                    document: error.to_json(),
                });
                break;
            }
            cause.push(if let Some(io) = source.downcast_ref::<std::io::Error>() {
                Cause::Io {
                    message: io.to_string(),
                    kind: format!("{:?}", io.kind()),
                    os_error: io.raw_os_error(),
                }
            } else {
                Cause::Other {
                    message: source.to_string(),
                }
            });
            next = source.source();
        }
        let context = self.context.as_deref();
        let mut hints = context.map_or_else(Vec::new, |context| context.hints.clone());
        let mut hint = String::new();
        let _ = self.write_template(&mut hint, self.code.hint());
        hints.push(hint);
        let mut details: Vec<_> = context
            .map_or(&[][..], |context| &context.details)
            .iter()
            .map(|entry| (entry.key, entry.value.clone()))
            .collect();
        for (key, arg) in self.args() {
            let Some(value) = arg.field() else { continue };
            if !details.iter().any(|(existing, _)| *existing == key) {
                details.push((key, value));
            }
        }
        for &(key, value) in self.code.details() {
            if !details.iter().any(|(existing, _)| *existing == key) {
                details.push((key, value.into()));
            }
        }
        ErrorFields {
            code: self.code,
            class: self.class(),
            severity: self.severity(),
            message: self.message(),
            hints,
            details,
            cause,
        }
    }

    /// Serializes the complete, ordered `sc-error/1` document through [`Self::fields`].
    #[must_use]
    pub fn to_json(&self) -> String {
        let fields = self.fields();
        let details = Field::Object(
            fields
                .details
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        );
        let cause = fields
            .cause
            .iter()
            .map(|cause| match cause {
                Cause::Error { document, .. } => document.clone(),
                Cause::Io {
                    message,
                    kind,
                    os_error,
                } => Field::Object(vec![
                    ("message".into(), message.as_str().into()),
                    ("kind".into(), kind.as_str().into()),
                    ("os_error".into(), os_error.map(i64::from).into()),
                ])
                .to_json(),
                Cause::Other { message } => {
                    Field::Object(vec![("message".into(), message.as_str().into())]).to_json()
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"schema\":\"sc-error/1\",\"code\":{},\"class\":{},\"severity\":{},\"message\":{},\"details\":{},\"hints\":{},\"cause\":[{}]}}",
            quote(fields.code.wire()),
            quote(fields.class.name()),
            quote(fields.severity.as_str()),
            quote(&fields.message),
            details.to_json(),
            Field::from(fields.hints).to_json(),
            cause
        )
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.replaced_message() {
            Some(message) => f.write_str(message),
            None => self.write_template(f, self.code.message()),
        }
    }
}

/// Debug shows the code, class, message and source; args are folded into the
/// message, and the details are opaque (only their count is shown).
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("code", &self.code)
            .field("class", &self.class())
            .field("message", &self.message())
            .field("source", &StdError::source(self))
            .field(
                "details",
                &self
                    .context
                    .as_deref()
                    .map_or(0, |context| context.details.len()),
            )
            .finish_non_exhaustive()
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.context
            .as_deref()?
            .source
            .as_deref()
            .map(|cause| -> &(dyn StdError + 'static) { cause })
    }
}
