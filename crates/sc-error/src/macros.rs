//! The `error_codes!` macro and the catalog data it emits.

use crate::row::{Class, Code};

/// Catalog data for one crate, emitted as `codes::CATALOG`; no file is written.
///
/// A consumer serializes it (for example to `docs/errors/<crate>.errors.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Catalog {
    /// Name of the crate that invoked the macro.
    pub crate_name: &'static str,
    /// Version of that crate.
    pub version: &'static str,
    /// Declared class names, in declaration order.
    pub classes: &'static [Class],
    /// One description per class in declaration order; empty when undeclared.
    pub class_descriptions: &'static [&'static str],
    /// One entry per declared code, in declaration order.
    pub errors: &'static [CatalogEntry],
}

/// Catalog-only data for one declared code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct CatalogEntry {
    /// Declared code and its row data.
    pub code: Code,
    /// Module path of the macro call site, for example `my_crate::codes`.
    pub module: &'static str,
    /// Catalog-only documentation text; empty unless the row declares one.
    pub description: &'static str,
    /// One entry per placeholder in declaration order, including undocumented ones.
    pub placeholders: &'static [PlaceholderDoc],
}

/// Catalog documentation for one message placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlaceholderDoc {
    /// Placeholder name without braces.
    pub name: &'static str,
    /// Type label; empty when undeclared.
    pub kind: &'static str,
    /// What the placeholder holds; empty when undeclared.
    pub description: &'static str,
}

/// Support for the macro expansion; not public API.
pub mod private {
    use super::{Catalog, CatalogEntry, PlaceholderDoc};
    use crate::arg::{Arg, Value};
    use crate::row::{Class, Code};
    pub use crate::row::{ClassRow, CodeRow};
    use crate::{Error, Ulid};

    /// Wraps a class row, which must be a `static`.
    #[must_use]
    pub const fn class(row: &'static ClassRow) -> Class {
        Class(row)
    }

    /// Wraps a code row, which must be a `static`.
    #[must_use]
    pub const fn code(row: &'static CodeRow) -> Code {
        Code(row)
    }

    /// Builds one declaration's catalog.
    #[must_use]
    pub const fn catalog(
        crate_name: &'static str,
        version: &'static str,
        classes: &'static [Class],
        class_descriptions: &'static [&'static str],
        errors: &'static [CatalogEntry],
    ) -> Catalog {
        Catalog {
            crate_name,
            version,
            classes,
            class_descriptions,
            errors,
        }
    }

    /// Builds one code's catalog entry.
    #[must_use]
    pub const fn entry(
        code: Code,
        module: &'static str,
        description: &'static str,
        placeholders: &'static [PlaceholderDoc],
    ) -> CatalogEntry {
        CatalogEntry {
            code,
            module,
            description,
            placeholders,
        }
    }

    /// Builds one placeholder's catalog documentation.
    #[must_use]
    pub const fn placeholder(
        name: &'static str,
        kind: &'static str,
        description: &'static str,
    ) -> PlaceholderDoc {
        PlaceholderDoc {
            name,
            kind,
            description,
        }
    }

    /// Builds an error; a generated constructor always passes the right values.
    #[must_use]
    pub fn error(code: Code, args: impl IntoIterator<Item = Arg>) -> Error {
        Error::new(code, args)
    }

    /// Position of `code` in `all`: the same row, else the first with its text.
    #[must_use]
    pub fn position(code: Code, all: &[Code]) -> Option<usize> {
        let same = all.iter().position(|row| row.same_row(code));
        same.or_else(|| all.iter().position(|row| *row == code))
    }

    /// Reads parameter `index`; `None` when another version of the library
    /// declared it differently.
    #[must_use]
    pub fn arg<'a, T: FromArg<'a>>(error: &'a Error, index: usize) -> Option<T> {
        T::from_arg(&error.args().nth(index)?.1.0)
    }

    /// Reads a `str` parameter; `None` as in [`arg`].
    #[must_use]
    pub fn arg_static(error: &Error, index: usize) -> Option<&'static str> {
        match error.args().nth(index)?.1.0 {
            Value::Static(value) => Some(value),
            _ => None,
        }
    }

    /// A type an enum field can have.
    pub trait FromArg<'a>: Sized {
        /// Reads a stored value.
        #[doc(hidden)]
        fn from_arg(value: &'a Value) -> Option<Self>;
    }

    macro_rules! from_arg {
        ($($ty:ty: $pattern:pat => $value:expr),* $(,)?) => {$(
            impl<'a> FromArg<'a> for $ty {
                fn from_arg(value: &'a Value) -> Option<Self> {
                    match value { $pattern => $value, _ => None }
                }
            }
        )*};
    }
    from_arg!(
        i32: Value::Int(value) => (*value).try_into().ok(),
        i64: Value::Int(value) => Some(*value),
        u32: Value::UInt(value) => (*value).try_into().ok(),
        u64: Value::UInt(value) => Some(*value),
        usize: Value::UInt(value) => (*value).try_into().ok(),
        f64: Value::Float(value) => Some(*value),
        bool: Value::Bool(value) => Some(*value),
        Ulid: Value::Ulid(value) => Some(*value),
        &'a str: Value::Text(value) => Some(&**value),
    );

    /// Byte range of the next placeholder name in `text` at or after `from`.
    pub(crate) const fn next_placeholder(text: &[u8], from: usize) -> Option<(usize, usize)> {
        let mut at = from;
        while at < text.len() {
            let byte = text[at];
            if (byte == b'{' || byte == b'}') && at + 1 < text.len() && text[at + 1] == byte {
                at += 2;
                continue;
            }
            if byte == b'{' {
                let mut end = at + 1;
                while end < text.len()
                    && (text[end] == b'_'
                        || text[end].is_ascii_alphabetic()
                        || (end > at + 1 && text[end].is_ascii_digit()))
                {
                    end += 1;
                }
                if end > at + 1 && end < text.len() && text[end] == b'}' {
                    return Some((at + 1, end));
                }
            }
            at += 1;
        }
        None
    }

    /// True when `text[start..end]` is `name`.
    pub(crate) const fn is_name(text: &[u8], start: usize, end: usize, name: &str) -> bool {
        let name = name.as_bytes();
        let mut at = 0;
        while at < name.len() && start + at < end && text[start + at] == name[at] {
            at += 1;
        }
        at == name.len() && start + at == end
    }
}

/// Declares a library's error classes and codes once.
///
/// # Grammar
///
/// ```text
/// error_codes! {
///     classes { CLASS [= "text"], ... }
///     [#[no_alloc]] [pub enum Name [kind KindName];]
///     NAME[(param [: type | : "label"] [= "text"], ...)] [wire "TEXT" | shares NAME] => CLASS, Severity, "message", "hint"
///         [, description = "catalog text"] [, details { key: "value" }];         // zero or more rows
/// }
/// ```
///
/// * `NAME` is the code. Its text is the wire string unless the row
///   has a `wire "TEXT"` clause: upper-case segments of `A-Z`, `0-9` and `_`
///   joined by `.`, each starting with a letter. The constructor is `name`.
/// * `enum Name;` adds an enum with one variant per row, named `DeviceLost`
///   for `DEVICE_LOST`, whose fields are the row's parameters. It is `Copy` and
///   never allocates. `?` turns it into an [`Error`](crate::Error), and
///   `Name::of(&error)` reads it back with its values.
/// * `#[no_alloc]` rejects a row whose `Error` would allocate: a text parameter
///   or more than two parameters.
/// * `kind KindName` adds an enum without values, as
///   [`error_group!`](crate::error_group) makes, for tables, sets and text from another process.
/// * `shares NAME` takes the wire string of an earlier row and marks this one
///   as a declared variant of it (see [`duplicate_wires`](crate::duplicate_wires)).
///   A row has `wire` or `shares`, never both.
/// * `description` is optional catalog-only text for rows whose message is
///   just `{detail}`; it defaults to the empty string.
/// * `details` supplies optional static string fields; occurrence fields with the same key win.
/// * `param` names are the placeholders, in the order the constructor takes
///   them. `message` and `hint` are string literals using `{param}`
///   placeholders (see [`fill`](crate::fill)).
/// * An unquoted `type` is one of `i32`, `i64`, `u32`, `u64`, `usize`, `f64`,
///   `bool`, `str` (a `&'static str`) or `ulid` (a [`Ulid`](crate::Ulid)). The constructor then
///   takes exactly that type, and the value also appears in the details under
///   the parameter's name. Up to two typed parameters allocate nothing.
/// * A quoted `label`, or none, takes any `impl Display` and stores its text.
///   The label is documentation only.
/// * `CLASS` must be declared in the same call (matching foreign class names also pass).
/// * `Severity` is `Error`, `Warning` or `Info`.
///
/// # Expansion
///
/// Emits bare items at the call site (a library calls it from `src/codes.rs`,
/// giving `crate::codes::X`): a `Class` const per class; a `Code` const per row;
/// `ALL: &[Code]`; `CLASSES: &[Class]`; `CATALOG: Catalog`; and one constructor
/// per row. Catalog entries retain code, module and documentation metadata;
/// runtime row data is read through the code getters.
///
/// # Examples
///
/// ```
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN(token) => PARSE, Error, "bad token {token}", "";
/// }
/// assert_eq!(parse_bad_token("x").to_string(), "bad token x");
/// ```
///
/// Typed parameters and an explicit wire text:
///
/// ```
/// sc_error::error_codes! {
///     classes { DEVICE }
///     LINK_SLOW(rate: f64, slot: usize) wire "LINK.SLOW"
///         => DEVICE, Error, "rate {rate} Hz at slot {slot}", "Lower the rate.";
/// }
/// let error = link_slow(59.94, 3);
/// assert_eq!(error.code().wire(), "LINK.SLOW");
/// assert_eq!(error.to_string(), "rate 59.94 Hz at slot 3");
/// assert!(error.to_json().contains(r#""details":{"rate":59.94,"slot":3}"#));
/// ```
///
/// A `{placeholder}` that is not a declared param, or a declared param that
/// neither the message nor the hint uses, does not compile (rule: every
/// placeholder is declared and every param is used; `{{`, `}}` and brace text
/// that is not `{identifier}`, such as `{1,32}`, are ignored):
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN(token) => PARSE, Error, "bad {token} at {line}", "";
/// }
/// ```
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN(token, line) => PARSE, Error, "bad {token}", "";
/// }
/// ```
///
/// A wrong argument count does not compile:
///
/// ```compile_fail,E0061
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN(token) => PARSE, Error, "bad token {token}", "";
/// }
/// let _ = parse_bad_token();
/// ```
///
/// A typed parameter takes only that type:
///
/// ```compile_fail,E0308
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT(at: i64) => PARSE, Error, "slot {at}", "";
/// }
/// let _ = slot("three");
/// ```
///
/// An unsupported parameter type does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT(at: i16) => PARSE, Error, "slot {at}", "";
/// }
/// ```
///
/// A row cannot have both `wire` and `shares`:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT => PARSE, Error, "slot", "";
///     GAP wire "GAP" shares SLOT => PARSE, Error, "gap", "";
/// }
/// ```
///
/// Wire text `A..X` does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT wire "A..X" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `a.x` does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT wire "a.x" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `1A` does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT wire "1A" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `A.1` does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT wire "A.1" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `A._` does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT wire "A._" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// A row class must be declared in the same call's classes block:
///
/// ```compile_fail
/// mod other {
///     sc_error::error_codes! {
///         classes { OTHER }
///         OTHER_X => OTHER, Error, "x", "";
///     }
/// }
/// use other::OTHER;
/// sc_error::error_codes! {
///     classes { PARSE }
///     OTHER_X => OTHER, Error, "x", "";
/// }
/// ```
#[macro_export]
macro_rules! error_codes {
    ($($declaration:tt)*) => { $crate::__private::error_codes! { ($crate) $($declaration)* } };
}
