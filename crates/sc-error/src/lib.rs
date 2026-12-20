//! One shared error value driven by declared code rows.
//!
//! A library declares its error classes and codes once with [`error_codes!`].
//! Every failure is then an [`Error`] built by a generated constructor, so
//! the library writes no error enum, no per-variant match and no code list.
//! Adapters (CLI exit status, language exceptions, logging, documentation)
//! read the declared data through [`Error::fields`], [`Class`] and
//! [`Catalog`].
//!
//! The crate has no dependencies and names nothing from any one project.
//!
//! # Examples
//!
//! ```
//! sc_error::error_codes! {
//!     classes { GRAPH }
//!     GRAPH_CYCLE as graph_cycle(node, edge) => GRAPH, Error,
//!         "graph has a cycle through {node}", "remove the edge {edge}";
//! }
//!
//! let err = graph_cycle("a", "a->b");
//! assert_eq!(err.code(), Some(GRAPH_CYCLE));
//! assert_eq!(err.class(), GRAPH);
//! assert_eq!(err.to_string(), "graph has a cycle through a");
//! assert_eq!(err.hint(), "remove the edge a->b");
//! ```

#![deny(missing_docs)]

mod check;
mod error;
mod fill;
mod macros;
mod row;

pub use check::{duplicate_wires, uncovered_classes};
pub use error::{Error, ErrorFields};
pub use fill::fill;
pub use macros::{Catalog, CatalogEntry};
pub use row::{Class, ClassRow, Code, CodeRow, Severity};

#[doc(hidden)]
pub use macros::private as __private;
