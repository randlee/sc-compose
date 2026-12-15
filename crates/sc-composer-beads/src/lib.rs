#![deny(missing_docs)]
//! Host-neutral Beads formula composition and validation.
//!
//! This crate owns the versioned `sc-compose/beads/v1` contract and invokes
//! the authoritative `bd` executable without depending on a CLI or adapter.

/// Declares a unit enum whose wire names are written once.
macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $wire:literal, )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $(
                $(#[$variant_meta])*
                #[serde(rename = $wire)]
                $variant,
            )+
        }

        impl $name {
            /// Every variant, in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Return the stable wire name.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire,)+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

/// Versioned Beads request and receipt contract types.
/// Fill the named message template with `Display` arguments.
macro_rules! msg {
    ($name:ident $(, $arg:expr)*) => {
        sc_composer::fill($crate::messages::$name, &[$(&$arg),*])
    };
}
mod messages;
mod messages_tests;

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
#[doc(inline)]
pub use direct::{
    DirectPourInput, DirectPourOutcome, PLAN_PATH_FIELD, RENDERED_FORMULA_FIELD, run_direct_pour,
};
#[doc(inline)]
pub use error::{
    BeadComposeError, BeadErrorClass, GraphConflictReason, GraphFormulaUnsupportedReason,
    GraphIdField, GraphRelationInvalidReason, RelationRuleInvalidReason,
};
#[doc(inline)]
pub use execute::{
    ExecuteInput, ExecuteOutcome, execute, execute_bead_request,
    execute_bead_request_with_diagnostics, execute_bead_request_with_options,
    execute_bead_request_with_options_and_runner, execute_bead_request_with_runner,
    execute_graph_revision_with_runner,
};
#[doc(inline)]
pub use revision::{
    ExistingGraphTarget, GraphApplyPartial, GraphChange, GraphField, GraphRevisionOptions,
    UncommittedPolicy, revision_options_for_request,
};
#[doc(inline)]
pub use runner::{CommandSpec, ProcessOutput, ProcessRunner, StdProcessRunner};

#[cfg(test)]
mod wire_enum_tests {
    use serde::Serialize;
    use serde::de::DeserializeOwned;

    use super::{
        BeadDependencyType, BeadOperation, BeadPourMode, BeadStage, GraphConflictReason,
        GraphField, GraphFormulaUnsupportedReason, GraphIdField, GraphRelationInvalidReason,
        RelationRuleInvalidReason,
    };

    fn assert_wire_names<T>(variants: &[T], as_str: fn(T) -> &'static str)
    where
        T: Copy + std::fmt::Debug + std::fmt::Display + PartialEq + Serialize + DeserializeOwned,
    {
        for variant in variants {
            let wire_name = as_str(*variant);
            let serialized = serde_json::to_value(variant).unwrap();
            assert_eq!(serialized, serde_json::Value::String(wire_name.to_owned()));
            assert_eq!(serde_json::from_value::<T>(serialized).unwrap(), *variant);
            assert_eq!(variant.to_string(), wire_name);
        }
    }

    #[test]
    fn bead_operation_wire_names_match_serde() {
        assert_wire_names(BeadOperation::ALL, BeadOperation::as_str);
    }

    #[test]
    fn bead_stage_wire_names_match_serde() {
        assert_wire_names(BeadStage::ALL, BeadStage::as_str);
    }

    #[test]
    fn bead_pour_mode_wire_names_match_serde() {
        assert_wire_names(BeadPourMode::ALL, BeadPourMode::as_str);
    }

    #[test]
    fn bead_dependency_type_wire_names_match_serde() {
        assert_wire_names(BeadDependencyType::ALL, BeadDependencyType::as_str);
    }

    #[test]
    fn graph_id_field_wire_names_match_serde() {
        assert_wire_names(GraphIdField::ALL, GraphIdField::as_str);
    }

    #[test]
    fn graph_relation_invalid_reason_wire_names_match_serde() {
        assert_wire_names(
            GraphRelationInvalidReason::ALL,
            GraphRelationInvalidReason::as_str,
        );
    }

    #[test]
    fn relation_rule_invalid_reason_wire_names_match_serde() {
        assert_wire_names(
            RelationRuleInvalidReason::ALL,
            RelationRuleInvalidReason::as_str,
        );
    }

    #[test]
    fn graph_formula_unsupported_reason_wire_names_match_serde() {
        assert_wire_names(
            GraphFormulaUnsupportedReason::ALL,
            GraphFormulaUnsupportedReason::as_str,
        );
    }

    #[test]
    fn graph_field_wire_names_match_serde() {
        assert_wire_names(GraphField::ALL, GraphField::as_str);
    }

    #[test]
    fn graph_conflict_reason_wire_names_match_serde() {
        assert_wire_names(GraphConflictReason::ALL, GraphConflictReason::as_str);
    }
}
