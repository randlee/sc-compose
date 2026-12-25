//! The `error_group!` macro: named sets of codes, matched exhaustively.

use crate::row::Code;

/// `left == right`, which is not yet allowed in a `const fn`.
const fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut at = 0;
    while at < left.len() && at < right.len() && left[at] == right[at] {
        at += 1;
    }
    at == left.len() && at == right.len()
}

/// Support for the macro expansion; not public API.
pub mod private {
    use super::{Code, same};

    const fn count(code: Code, codes: &[Code]) -> usize {
        let (mut found, mut index) = (0, 0);
        while index < codes.len() {
            if same(code.wire(), codes[index].wire()) {
                found += 1;
            }
            index += 1;
        }
        found
    }

    /// True when no wire text repeats in `codes`.
    #[must_use]
    pub const fn distinct(codes: &[Code]) -> bool {
        let mut index = 0;
        while index < codes.len() {
            if count(codes[index], codes) != 1 {
                return false;
            }
            index += 1;
        }
        true
    }

    /// True when every one of `all` is in `codes`.
    #[must_use]
    pub const fn covers(codes: &[Code], all: &[Code]) -> bool {
        let mut index = 0;
        while index < all.len() {
            if count(all[index], codes) == 0 {
                return false;
            }
            index += 1;
        }
        true
    }
}

/// Declares a named group of codes, from one crate or several, as an enum.
///
/// A group lets a `match` handle every error in a chosen set, with the
/// compiler checking that none is forgotten. It needs only the public
/// [`Code`](crate::Code) constants of the crates it lists, and one code may be
/// in many groups. Looking a member up never allocates.
///
/// `covers LIST` after the name makes the build fail when a code in `LIST`,
/// for example a library's `codes::ALL`, has no variant. A code declared with
/// `shares` matches, and is covered by, the variant of the code it shares.
///
/// The macro generates the enum with `Clone, Copy, Debug, PartialEq, Eq,
/// Hash`, the constant `ALL`, and `code`, `of`, `of_code` and `of_wire`.
/// Attributes on the enum and its variants are kept. `ALL` and `CODES` are
/// reserved: a variant cannot have either name. Put `#[cfg(...)]` on the whole
/// invocation, not on the enum or a variant, because the generated code names both.
///
/// # Examples
///
/// ```
/// mod codes {
///     sc_error::error_codes! {
///         classes { DEVICE }
///         LOST => DEVICE, Error, "device lost", "Reconnect it.";
///         BUSY => DEVICE, Error, "device busy", "Wait.";
///     }
/// }
/// sc_error::error_group! {
///     /// Every failure this module handles.
///     enum Failure covers codes::ALL {
///         Lost = codes::LOST,
///         Busy = codes::BUSY,
///     }
/// }
/// let action = match Failure::of(&codes::busy()) {
///     Some(Failure::Lost) => "reconnect",
///     Some(Failure::Busy) => "wait",
///     None => "report",
/// };
/// assert_eq!(action, "wait");
/// assert_eq!(Failure::of_wire("LOST"), Some(Failure::Lost));
/// ```
///
/// A `match` that misses a member does not compile:
///
/// ```compile_fail,E0004
/// sc_error::error_group! {
///     enum Failure { Io = sc_error::standard::ERR_IO, Usage = sc_error::standard::ERR_USAGE }
/// }
/// fn action(failure: Failure) -> &'static str {
///     match failure { Failure::Io => "retry" }
/// }
/// ```
///
/// Nor does a group that misses a code it covers:
///
/// ```compile_fail,E0080
/// sc_error::error_group! {
///     enum Failure covers sc_error::standard::ALL { Io = sc_error::standard::ERR_IO }
/// }
/// ```
///
/// Nor one that lists a code twice:
///
/// ```compile_fail,E0080
/// sc_error::error_group! {
///     enum Failure { Io = sc_error::standard::ERR_IO, Disk = sc_error::standard::ERR_IO }
/// }
/// ```
#[macro_export]
macro_rules! error_group {
    (
        $(#[$meta:meta])*
        $vis:vis enum $group:ident $(covers $all:path)? {
            $($(#[$vmeta:meta])* $variant:ident = $code:path),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[::core::prelude::v1::derive(
            ::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug,
            ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash
        )]
        $vis enum $group {
            $($(#[$vmeta])* #[doc = ::core::concat!("Code `", ::core::stringify!($code), "`.")] $variant),+
        }

        #[allow(dead_code, deprecated, reason = "generated; lookups may be unused and members deprecated")]
        impl $group {
            /// Every member, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            const CODES: &'static [$crate::Code] = &[$($code),+];

            /// Returns the member's code.
            #[must_use]
            pub const fn code(self) -> $crate::Code {
                Self::CODES[self as ::core::primitive::usize]
            }

            /// Returns the member for the error's code; `None` when it is outside the group.
            #[must_use]
            pub fn of(__error: &$crate::Error) -> ::core::option::Option<Self> {
                Self::of_code(__error.code())
            }

            /// Returns the member for `code`.
            #[must_use]
            pub fn of_code(__code: $crate::Code) -> ::core::option::Option<Self> {
                Self::of_wire(__code.wire())
            }

            /// Returns the member for a code's wire text, whatever produced it.
            #[must_use]
            pub fn of_wire(__wire: &::core::primitive::str) -> ::core::option::Option<Self> {
                for __member in Self::ALL {
                    if __member.code().wire() == __wire {
                        return ::core::option::Option::Some(*__member);
                    }
                }
                ::core::option::Option::None
            }
        }

        #[allow(deprecated, reason = "generated; the group may be deprecated")]
        const _: () = ::core::assert!(
            $crate::__private::distinct($group::CODES),
            "error group lists one code twice",
        );
        $(#[allow(deprecated, reason = "generated; the group may be deprecated")]
        const _: () = ::core::assert!(
            $crate::__private::covers($group::CODES, $all),
            "error group does not list every code it covers",
        );)?
    };
}
