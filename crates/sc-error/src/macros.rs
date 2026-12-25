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
    use crate::row::{Class, Code};
    pub use crate::row::{ClassRow, CodeRow};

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

    /// True when a class name occurs in the declared class slice.
    #[must_use]
    pub const fn class_declared(class: Class, classes: &[Class]) -> bool {
        let name = class.name();
        let (mut found, mut index) = (false, 0);
        while index < classes.len() {
            found |= is_name(name.as_bytes(), 0, name.len(), classes[index].name());
            index += 1;
        }
        found
    }

    /// True for `[A-Z][A-Z0-9_]*(\.[A-Z][A-Z0-9_]*)*`.
    #[must_use]
    pub const fn wire_valid(wire: &str) -> bool {
        let wire = wire.as_bytes();
        let (mut at, mut starts) = (0, true);
        while at < wire.len() {
            starts = match wire[at] {
                b'A'..=b'Z' => false,
                b'0'..=b'9' | b'_' if !starts => false,
                b'.' if !starts => true,
                _ => return false,
            };
            at += 1;
        }
        !starts
    }

    /// Last element; the macro uses it to let an optional `shares` clause override a default.
    #[must_use]
    pub const fn last<T: Copy, const N: usize>(items: [T; N]) -> T {
        items[N - 1]
    }

    /// True when every `{identifier}` placeholder in `message` and `hint` is one of
    /// `params` and every one of `params` appears in `message` or `hint`. The macro
    /// checks this for each row at compile time.
    ///
    /// A placeholder is [`fill`](crate::fill)'s: `{`, an ASCII identifier
    /// (`[A-Za-z_][A-Za-z0-9_]*`) and `}`. `{{` and `}}` are literal braces; any
    /// other brace text (`{}`, `{1,32}`, `{a b}`) is not a placeholder.
    #[must_use]
    pub const fn placeholders_match(message: &str, hint: &str, params: &[&str]) -> bool {
        let (message, hint) = (message.as_bytes(), hint.as_bytes());
        let mut index = 0;
        while index < params.len() {
            if !mentions(message, params[index]) && !mentions(hint, params[index]) {
                return false;
            }
            index += 1;
        }
        declared(message, params) && declared(hint, params)
    }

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

    /// True when `text` has the placeholder `name`.
    const fn mentions(text: &[u8], name: &str) -> bool {
        let mut from = 0;
        while let Some((start, end)) = next_placeholder(text, from) {
            if is_name(text, start, end, name) {
                return true;
            }
            from = end + 1;
        }
        false
    }

    /// True when every placeholder in `text` is one of `params`.
    const fn declared(text: &[u8], params: &[&str]) -> bool {
        let mut from = 0;
        while let Some((start, end)) = next_placeholder(text, from) {
            let (mut found, mut index) = (false, 0);
            while index < params.len() {
                found |= is_name(text, start, end, params[index]);
                index += 1;
            }
            if !found {
                return false;
            }
            from = end + 1;
        }
        true
    }

    /// True when `ctor` is `wire` lower-cased (the macro checks this at compile time).
    #[must_use]
    pub const fn ctor_matches(wire: &str, ctor: &str) -> bool {
        let (wire, ctor) = (wire.as_bytes(), ctor.as_bytes());
        if wire.len() != ctor.len() {
            return false;
        }
        let mut at = 0;
        while at < wire.len() {
            if wire[at].to_ascii_lowercase() != ctor[at] {
                return false;
            }
            at += 1;
        }
        true
    }
}

/// Declares a library's error classes and codes once.
///
/// # Grammar
///
/// ```text
/// error_codes! {
///     classes { CLASS [= "text"], ... }                 // one or more, trailing comma ok
///     NAME as ctor(param [: type | : "label"] [= "text"], ...) [wire "TEXT" | shares NAME] => CLASS, Severity, "message", "hint"
///         [, description = "catalog text"] [, details { key: "value" }];         // zero or more rows, each ends with ';'
/// }
/// ```
///
/// * `NAME` is the code identifier. Its text is the wire string unless the row
///   has a `wire "TEXT"` clause: upper-case segments of `A-Z`, `0-9` and `_`
///   joined by `.`, each starting with a letter.
/// * `shares NAME` takes the wire string of an earlier row and marks this one
///   as a declared variant of it (see [`duplicate_wires`](crate::duplicate_wires)).
///   A row has `wire` or `shares`, never both.
/// * `description` is optional catalog-only text for rows whose message is
///   just `{detail}`; it defaults to the empty string.
/// * `details` supplies optional static string fields; occurrence fields with the same key win.
/// * `ctor` is the constructor name and must be `NAME` lower-cased. A
///   `macro_rules!` macro cannot change case, so the row names it and a
///   compile-time check rejects a mismatch.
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
///     PARSE_BAD_TOKEN as parse_bad_token(token) => PARSE, Error, "bad token {token}", "";
/// }
/// assert_eq!(parse_bad_token("x").to_string(), "bad token x");
/// ```
///
/// Typed parameters and an explicit wire text:
///
/// ```
/// sc_error::error_codes! {
///     classes { DEVICE }
///     LINK_SLOW as link_slow(rate: f64, slot: usize) wire "LINK.SLOW"
///         => DEVICE, Error, "rate {rate} Hz at slot {slot}", "Lower the rate.";
/// }
/// let error = link_slow(59.94, 3);
/// assert_eq!(error.code().wire(), "LINK.SLOW");
/// assert_eq!(error.to_string(), "rate 59.94 Hz at slot 3");
/// assert!(error.to_json().contains(r#""details":{"rate":59.94,"slot":3}"#));
/// ```
///
/// A constructor that is not the lower-cased name does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN as parse_bad(token) => PARSE, Error, "bad token {token}", "";
/// }
/// ```
///
/// A `{placeholder}` that is not a declared param, or a declared param that
/// neither the message nor the hint uses, does not compile (rule: every
/// placeholder is declared and every param is used; `{{`, `}}` and brace text
/// that is not `{identifier}`, such as `{1,32}`, are ignored):
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN as parse_bad_token(token) => PARSE, Error, "bad {token} at {line}", "";
/// }
/// ```
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN as parse_bad_token(token, line) => PARSE, Error, "bad {token}", "";
/// }
/// ```
///
/// A wrong argument count does not compile:
///
/// ```compile_fail,E0061
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN as parse_bad_token(token) => PARSE, Error, "bad token {token}", "";
/// }
/// let _ = parse_bad_token();
/// ```
///
/// A typed parameter takes only that type:
///
/// ```compile_fail,E0308
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot(at: i64) => PARSE, Error, "slot {at}", "";
/// }
/// let _ = slot("three");
/// ```
///
/// An unsupported parameter type does not compile:
///
/// ```compile_fail
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot(at: i16) => PARSE, Error, "slot {at}", "";
/// }
/// ```
///
/// A row cannot have both `wire` and `shares`:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot() => PARSE, Error, "slot", "";
///     GAP as gap() wire "GAP" shares SLOT => PARSE, Error, "gap", "";
/// }
/// ```
///
/// Wire text `A..X` does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot() wire "A..X" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `a.x` does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot() wire "a.x" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `1A` does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot() wire "1A" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `A.1` does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot() wire "A.1" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// Wire text `A._` does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     SLOT as slot() wire "A._" => PARSE, Error, "slot", "";
/// }
/// ```
///
/// A row class must be declared in the same call's classes block:
///
/// ```compile_fail,E0080
/// mod other {
///     sc_error::error_codes! {
///         classes { OTHER }
///         OTHER_X as other_x() => OTHER, Error, "x", "";
///     }
/// }
/// use other::OTHER;
/// sc_error::error_codes! {
///     classes { PARSE }
///     OTHER_X as other_x() => OTHER, Error, "x", "";
/// }
/// ```
#[macro_export]
macro_rules! error_codes {
    (
        classes { $($class:ident $(= $cdesc:literal)?),+ $(,)? }
        $(
            $name:ident as $ctor:ident ( $($param:ident $(: $ptype:tt)? $(= $pdesc:literal)?),* $(,)? ) $(wire $text:literal)? $(shares $wire:ident)?
                => $cls:ident, $sev:ident, $msg:literal, $hint:literal $(, description = $desc:literal)? $(, details { $($detail_key:ident : $detail_value:literal),* $(,)? })? ;
        )*
    ) => {
            $(
                #[doc = ::core::concat!("Class `", ::core::stringify!($class), "`.")]
                pub const $class: $crate::Class = {
                    static ROW: $crate::__private::ClassRow = $crate::__private::ClassRow { name: ::core::stringify!($class) };
                    $crate::__private::class(&ROW)
                };
            )+
            $(
                #[doc = ::core::concat!("Code `", ::core::stringify!($name), "`: ", $msg)]
                pub const $name: $crate::Code = {
                    static ROW: $crate::__private::CodeRow = $crate::__private::CodeRow {
                        wire: $crate::__private::last([::core::stringify!($name) $(, $text)? $(, $wire.wire())?]),
                        class: $cls,
                        severity: $crate::Severity::$sev,
                        message: $msg,
                        hint: $hint,
                        params: &[$(::core::stringify!($param)),*],
                        details: &[$($((::core::stringify!($detail_key), $detail_value)),*)?],
                        shares_wire: $crate::__private::last([false $(, !::core::stringify!($wire).is_empty())?]),
                    };
                    $crate::__private::code(&ROW)
                };
                const _: () = ::core::assert!(
                    $crate::__private::ctor_matches(::core::stringify!($name), ::core::stringify!($ctor)),
                    "constructor name must be the lower-cased code name",
                );
                const _: () = ::core::assert!(
                    [$($text,)? $(::core::stringify!($wire),)? ""].len() < 3,
                    "a row takes `wire` or `shares`, not both",
                );
                const _: () = ::core::assert!(
                    $crate::__private::wire_valid($name.wire()),
                    "wire text must be upper-case segments of A-Z, 0-9 and _, joined by '.', each starting with a letter",
                );
                const _: () = ::core::assert!(
                    $crate::__private::placeholders_match($msg, $hint, &[$(::core::stringify!($param)),*]),
                    "every placeholder in message and hint must be a declared param, and every declared param must appear in message or hint",
                );
                const _: () = ::core::assert!(
                    $crate::__private::class_declared($cls, CLASSES),
                    "row class must be declared in this call's classes block",
                );
                #[doc = ::core::concat!("Builds `", ::core::stringify!($name), "`: ", $msg)]
                #[allow(clippy::needless_pass_by_value, reason = "generated; callers pass temporaries")]
                pub fn $ctor($($param: $crate::__param!(type $($ptype)?)),*) -> $crate::Error {
                    $crate::Error::new($name, [$($crate::__param!(arg $param $($ptype)?)),*])
                }
            )*

            /// Every declared code, in declaration order.
            pub const ALL: &[$crate::Code] = &[$($name),*];
            /// Every declared class, in declaration order.
            pub const CLASSES: &[$crate::Class] = &[$($class),+];
            /// Catalog data for documentation tooling; writes no file.
            pub const CATALOG: $crate::Catalog = $crate::__private::catalog(
                ::core::env!("CARGO_PKG_NAME"),
                ::core::env!("CARGO_PKG_VERSION"),
                CLASSES,
                &[$(::core::concat!("" $(, $cdesc)?)),+],
                &[$($crate::__private::entry(
                    $name,
                    ::core::module_path!(),
                    ::core::concat!("" $(, $desc)?),
                    &[$($crate::__private::placeholder(
                        ::core::stringify!($param),
                        ::core::concat!("" $(, $crate::__param!(label $ptype))?),
                        ::core::concat!("" $(, $pdesc)?),
                    )),*],
                )),*],
            );
    };
}

/// Parameter type, argument conversion and catalog label for `error_codes!`.
#[doc(hidden)]
#[macro_export]
macro_rules! __param {
    (type i32) => { ::core::primitive::i32 };
    (type i64) => { ::core::primitive::i64 };
    (type u32) => { ::core::primitive::u32 };
    (type u64) => { ::core::primitive::u64 };
    (type usize) => { ::core::primitive::usize };
    (type f64) => { ::core::primitive::f64 };
    (type bool) => { ::core::primitive::bool };
    (type str) => { &'static ::core::primitive::str };
    (type ulid) => { $crate::Ulid };
    (type $($label:literal)?) => { impl ::core::fmt::Display };
    (arg $param:ident $kind:ident) => { <$crate::Arg as ::core::convert::From<_>>::from($param) };
    (arg $param:ident $($label:literal)?) => { $crate::Arg::display($param) };
    (label $label:literal) => { $label };
    (label $kind:ident) => { ::core::stringify!($kind) };
}
