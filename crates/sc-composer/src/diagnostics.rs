//! Structured diagnostics and stable `ERR_*` codes.

mod code_table;
mod envelope;
mod filesystem;
mod record;
mod schema;

/// Stable schema version for diagnostics and machine-readable result payloads.
pub const DIAGNOSTIC_SCHEMA_VERSION: &str = "1";

pub use envelope::DiagnosticEnvelope;
pub(crate) use filesystem::{FilesystemOperation, filesystem_failure};
pub use record::{Diagnostic, include_chain_text};
pub use schema::{DiagnosticCode, DiagnosticSeverity, ErrorClass};
