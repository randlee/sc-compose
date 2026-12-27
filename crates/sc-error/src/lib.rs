//! One shared error value driven by declared code rows.
//!
//! A library declares its error classes and codes once with [`error_codes!`].
//! Every failure is then an [`Error`] built by a generated constructor, so
//! the library writes no error enum, no per-variant match and no code list.
//! Adapters (CLI exit status, language exceptions, logging, documentation)
//! read the declared data through [`Error::fields`], [`Class`] and
//! [`Catalog`].
//!
//! The crate has no third-party dependencies and names nothing from any one project.
//! The [`strategies`] page says how to use it well.
//!
//! # Examples
//!
//! ```
//! sc_error::error_codes! {
//!     classes { GRAPH }
//!     GRAPH_CYCLE(node, edge) => GRAPH, Error,
//!         "graph has a cycle through {node}", "remove the edge {edge}";
//! }
//!
//! let err = graph_cycle("a", "a->b");
//! assert_eq!(err.code(), GRAPH_CYCLE);
//! assert_eq!(err.class(), GRAPH);
//! assert_eq!(err.to_string(), "graph has a cycle through a");
//! assert_eq!(err.fields().hints.last().unwrap(), "remove the edge a->b");
//! ```

#![deny(missing_docs)]

mod arg;
mod check;
#[cfg(feature = "conformance")]
pub mod conformance;
mod error;
mod field;
mod fill;
mod group;
mod macros;
mod row;
#[cfg(any(doc, doctest))]
#[doc = include_str!("../docs/strategies.md")]
pub mod strategies {}
/// Standard cross-product codes and constructors.
pub mod standard;

pub use arg::{Arg, Ulid};
pub use check::{conflicting_classes, duplicate_wires, empty_hints, uncovered_classes};
pub use error::{Cause, Error, ErrorFields};
pub use field::{Detail, Field, Finite};
pub use fill::fill;
pub use macros::{Catalog, CatalogEntry, PlaceholderDoc};
pub use row::{Class, Code, Severity};

/// Support for the macro expansions; not public API and free to change.
#[doc(hidden)]
pub mod __private {
    pub use crate::group::private::*;
    pub use crate::macros::private::*;
    pub use sc_error_macros::error_codes;
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

#[cfg(doctest)]
#[doc = include_str!("../tests/compile_fail.md")]
struct CompileFail;
