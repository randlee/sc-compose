//! The `error_codes!` macro and the catalog data it emits.

use crate::row::Severity;

/// Catalog data for one crate, emitted as `codes::CATALOG`; no file is written.
///
/// A consumer serializes it (for example to `docs/errors/<crate>.errors.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Catalog {
    /// Name of the crate that invoked the macro.
    pub crate_name: &'static str,
    /// Version of that crate.
    pub version: &'static str,
    /// Declared class names, in declaration order.
    pub classes: &'static [&'static str],
    /// One entry per declared code, in declaration order.
    pub errors: &'static [CatalogRow],
}

/// Catalog data for one code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogRow {
    /// Wire spelling.
    pub code: &'static str,
    /// Module path of the macro call site, for example `my_crate::codes`.
    pub module: &'static str,
    /// Class name.
    pub class: &'static str,
    /// Severity.
    pub severity: Severity,
    /// Message template.
    pub message: &'static str,
    /// Placeholder names in declaration order.
    pub placeholders: &'static [&'static str],
    /// Hint template.
    pub hint: &'static str,
    /// Catalog-only documentation text; empty unless the row declares one.
    pub description: &'static str,
    /// True when this row is a declared variant sharing an earlier row's wire.
    pub shares_wire: bool,
}

/// Support for the macro expansion; not public API.
pub mod private {
    /// Last element; the macro uses it to let an optional `shares` clause override a default.
    #[must_use]
    pub const fn last<T: Copy, const N: usize>(items: [T; N]) -> T {
        items[N - 1]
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
///     classes { CLASS, CLASS, ... }                 // one or more, trailing comma ok
///     NAME as ctor(param, ...) [shares WIRE] => CLASS, Severity, "message", "hint"
///         [, description = "catalog text"];         // zero or more rows, each ends with ';'
/// }
/// ```
///
/// * `NAME` is the code identifier; its text is the wire string unless the
///   row has a `shares WIRE` clause, which makes `WIRE` the wire string and
///   marks the row as a declared variant of an earlier row (see
///   [`duplicate_wires`](crate::duplicate_wires)).
/// * `description` is optional catalog-only text for rows whose message is
///   just `{detail}`; it defaults to the empty string.
/// * `ctor` is the constructor name and must be `NAME` lower-cased. A
///   `macro_rules!` macro cannot change case, so the row names it and a
///   compile-time check rejects a mismatch.
/// * `param` names are the placeholders, in the order the constructor takes
///   them. `message` and `hint` are string literals using `{param}`
///   placeholders (see [`fill`](crate::fill)).
/// * `CLASS` must be declared in the `classes` block of the same call.
/// * `Severity` is `Error`, `Warning` or `Info`.
///
/// # Expansion
///
/// Emits bare items at the call site (a library calls it from `src/codes.rs`,
/// giving `crate::codes::X`): a `Class` const per class; a `Code` const per
/// row; `ALL: &[Code]`; `CLASSES: &[Class]`; `CATALOG: Catalog`; and one
/// `pub fn ctor(param: impl Display, ..) -> Error` per row. Each
/// class and code owns a hidden `static` row inside its const, so identity
/// is the row address.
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
/// A constructor that is not the lower-cased name does not compile:
///
/// ```compile_fail,E0080
/// sc_error::error_codes! {
///     classes { PARSE }
///     PARSE_BAD_TOKEN as parse_bad(token) => PARSE, Error, "bad token {token}", "";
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
#[macro_export]
macro_rules! error_codes {
    (
        classes { $($class:ident),+ $(,)? }
        $(
            $name:ident as $ctor:ident ( $($param:ident),* $(,)? ) $(shares $wire:ident)?
                => $cls:ident, $sev:ident, $msg:literal, $hint:literal $(, description = $desc:literal)? ;
        )*
    ) => {
            $(
                #[doc = concat!("Class `", stringify!($class), "`.")]
                pub const $class: $crate::Class = {
                    static ROW: $crate::ClassRow = $crate::ClassRow { name: stringify!($class) };
                    $crate::Class::new(&ROW)
                };
            )+
            $(
                #[doc = concat!("Code `", stringify!($name), "`: ", $msg)]
                pub const $name: $crate::Code = {
                    static ROW: $crate::CodeRow = $crate::CodeRow {
                        wire: $crate::__private::last([stringify!($name) $(, stringify!($wire))?]),
                        class: $cls,
                        severity: $crate::Severity::$sev,
                        message: $msg,
                        hint: $hint,
                        params: &[$(stringify!($param)),*],
                        shares_wire: $crate::__private::last([false $(, !stringify!($wire).is_empty())?]),
                    };
                    $crate::Code::new(&ROW)
                };
                const _: () = assert!(
                    $crate::__private::ctor_matches(stringify!($name), stringify!($ctor)),
                    "constructor name must be the lower-cased code name",
                );
                #[doc = concat!("Builds `", stringify!($name), "`: ", $msg)]
                #[allow(clippy::needless_pass_by_value, reason = "generated; callers pass temporaries")]
                pub fn $ctor($($param: impl ::core::fmt::Display),*) -> $crate::Error {
                    $crate::Error::new($name, &[$(&$param as &dyn ::core::fmt::Display),*])
                }
            )*

            /// Every declared code, in declaration order.
            pub const ALL: &[$crate::Code] = &[$($name),*];
            /// Every declared class, in declaration order.
            pub const CLASSES: &[$crate::Class] = &[$($class),+];
            /// Catalog data for documentation tooling; writes no file.
            pub const CATALOG: $crate::Catalog = $crate::Catalog {
                crate_name: env!("CARGO_PKG_NAME"),
                version: env!("CARGO_PKG_VERSION"),
                classes: &[$(stringify!($class)),+],
                errors: &[$($crate::CatalogRow {
                    code: $crate::__private::last([stringify!($name) $(, stringify!($wire))?]),
                    module: module_path!(),
                    class: stringify!($cls),
                    severity: $crate::Severity::$sev,
                    message: $msg,
                    placeholders: &[$(stringify!($param)),*],
                    hint: $hint,
                    description: concat!("" $(, $desc)?),
                    shares_wire: $crate::__private::last([false $(, !stringify!($wire).is_empty())?]),
                }),*],
            };
    };
}
