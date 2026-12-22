#![deny(missing_docs)]
//! Host-neutral Beads formula composition and validation.
//!
//! This crate owns the versioned `sc-compose/beads/v1` contract and invokes
//! the authoritative `bd` executable without depending on a CLI or adapter.

/// The `BEADS_*` code table.
pub mod codes;
/// Versioned Beads request and receipt contract types.
pub mod contract;
mod direct;
/// Stable Beads composition error types and codes.
pub mod error;
mod error_json;
/// Render-to-`bd` operation staging.
pub mod execute;
mod expressions;
mod formula;
mod graph;
mod paths;
mod pour;
mod relation_rules;
/// Fixed-delimiter formula rendering.
pub mod render;
mod request;
/// Graph revision policy, targets and change descriptions.
pub mod revision;
/// Injectable direct-process runner abstraction.
pub mod runner;
mod snapshot;

#[cfg(test)]
#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
#[cfg(test)]
mod repour_tests;

#[doc(inline)]
pub use contract::{
    BEADS_SCHEMA_V1, BeadComposeReceipt, BeadComposeRequest, BeadDependencyType, BeadDiagnostic,
    BeadEdgeAction, BeadEndpoint, BeadExecutionOptions, BeadGraph, BeadGraphEdge, BeadGraphMode,
    BeadGraphNode, BeadGraphProvenance, BeadId, BeadNodeAction, BeadOperation, BeadOutcome,
    BeadPourMode, BeadRelation, BeadRenderBy, BeadStage, BeadStageOutcome, BeadStageReceipt,
    DependencyName, FormulaName, GraphDependencyType, GraphEndpoint, GraphRef, MissingEdge,
    PROVENANCE_KEY, PourAuthorization, ReceiptOutput, RefusedBeadComposeReceipt,
    RequestParseOutcome, Sha256Digest, StepId, parse_relations, parse_request,
    parse_request_for_operation, parse_request_with_outcome,
};
pub use direct::error_cleanup_warning as cleanup_warning;
#[doc(inline)]
pub use direct::{
    DirectPourInput, DirectPourOutcome, PLAN_PATH_FIELD, RENDERED_FORMULA_FIELD, run_direct_pour,
};
#[doc(inline)]
pub use error::{
    BeadComposeError, GraphConflictReason, GraphFormulaUnsupportedReason, GraphIdField,
    GraphRelationInvalidReason, MissingEdges, PathRule, RelationRuleInvalidReason, error_code,
    error_stage,
};
pub use error_json::cleanup_diagnostics;
#[doc(inline)]
pub use execute::{ExecuteInput, ExecuteOutcome, execute};
#[doc(inline)]
pub use request::{parse_json_value, request_preflight};
#[doc(inline)]
pub use revision::{
    ExistingGraphTarget, GraphApplyPartial, GraphChange, GraphField, GraphRevisionOptions,
    UncommittedPolicy, revision_options_for_request,
};
#[doc(inline)]
pub use runner::{CommandSpec, ProcessOutput, ProcessRunner, StdProcessRunner};

#[cfg(test)]
mod wire_enum_tests;
