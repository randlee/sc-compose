//! Data only: the stable `BEADS_*` codes and the row of each
//! [`BeadComposeError`] condition. Logic lives in `error.rs`.

use super::{BeadCode, BeadComposeError, BeadErrorClass, BeadStage};

impl BeadComposeError {
    /// Stable invalid direct-pour request code.
    pub const DIRECT_REQUEST_INVALID_CODE: &'static str = "BEADS_DIRECT_REQUEST_INVALID";
    /// Stable direct-pour staging failure code.
    pub const DIRECT_STAGING_FAILED_CODE: &'static str = "BEADS_DIRECT_STAGING_FAILED";
    /// Stable direct-pour source lookup failure code.
    pub const DIRECT_SOURCE_FAILED_CODE: &'static str = "BEADS_DIRECT_SOURCE_FAILED";
    /// Stable direct-pour source snapshot failure code.
    pub const DIRECT_SNAPSHOT_FAILED_CODE: &'static str = "BEADS_DIRECT_SNAPSHOT_FAILED";
    /// Stable code for [`BeadComposeError::ProcessCaptureFailed`].
    const BD_CAPTURE_FAILED_CODE: &'static str = "BEADS_BD_CAPTURE_FAILED";

    /// Stable code for request-file read failures.
    pub const REQUEST_READ_FAILED_CODE: &'static str = "BEADS_REQUEST_READ_FAILED";

    /// Stable code for malformed requests, available without constructing an error.
    pub const REQUEST_DESERIALIZATION_FAILED_CODE: &'static str =
        "BEADS_REQUEST_DESERIALIZATION_FAILED";

    /// Stable code for [`BeadComposeError::RelationEndpointInvalid`].
    pub const RELATION_ENDPOINT_INVALID_CODE: &'static str = "BEADS_RELATION_ENDPOINT_INVALID";

    /// Stable code for [`BeadComposeError::RelationRuleInvalid`].
    pub const RELATION_RULE_INVALID_CODE: &'static str = "BEADS_RELATION_RULE_INVALID";

    /// Stable code for [`BeadComposeError::UnknownSchema`].
    pub const UNKNOWN_SCHEMA_CODE: &'static str = "BEADS_UNKNOWN_SCHEMA";

    /// Stable code for [`BeadComposeError::FormulaPathNotFile`].
    pub const FORMULA_NOT_FILE_CODE: &'static str = "BEADS_FORMULA_NOT_FILE";

    /// Stable code for [`BeadComposeError::FormulaExtensionUnsupported`].
    pub const FORMULA_EXTENSION_UNSUPPORTED_CODE: &'static str =
        "BEADS_FORMULA_EXTENSION_UNSUPPORTED";

    /// Stable code for [`BeadComposeError::TemplatePathInvalid`].
    pub const TEMPLATE_PATH_INVALID_CODE: &'static str = "BEADS_TEMPLATE_PATH_INVALID";

    /// Stable code for [`BeadComposeError::OutputPathInvalid`].
    pub const OUTPUT_PATH_INVALID_CODE: &'static str = "BEADS_OUTPUT_PATH_INVALID";

    /// Stable code for [`BeadComposeError::TemplateOutsideWorkingDirectory`].
    pub const TEMPLATE_OUTSIDE_WORKING_DIR_CODE: &'static str =
        "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR";

    /// Stable code for [`BeadComposeError::OutputOutsideWorkingDirectory`].
    pub const OUTPUT_OUTSIDE_WORKING_DIR_CODE: &'static str = "BEADS_OUTPUT_OUTSIDE_WORKING_DIR";

    /// Stable code for [`BeadComposeError::OutputPathSymlink`].
    pub const OUTPUT_PATH_SYMLINK_CODE: &'static str = "BEADS_OUTPUT_PATH_SYMLINK";

    /// Stable code for [`BeadComposeError::PathNotUtf8`].
    pub const PATH_NOT_UTF8_CODE: &'static str = "BEADS_PATH_NOT_UTF8";

    /// Stable code for [`BeadComposeError::BeadVariableKeyInvalid`].
    pub const VARIABLE_KEY_INVALID_CODE: &'static str = "BEADS_VARIABLE_KEY_INVALID";

    /// Stable code for [`BeadComposeError::BeadVariableKeyDuplicate`].
    pub const VARIABLE_KEY_DUPLICATE_CODE: &'static str = "BEADS_VARIABLE_KEY_DUPLICATE";

    /// Stable code for [`BeadComposeError::BeadVariableValueInvalid`].
    pub const VARIABLE_VALUE_INVALID_CODE: &'static str = "BEADS_VARIABLE_VALUE_INVALID";

    /// Stable code for [`BeadComposeError::FormulaNameRequired`].
    pub const FORMULA_NAME_REQUIRED_CODE: &'static str = "BEADS_FORMULA_NAME_REQUIRED";

    /// Stable code for [`BeadComposeError::PourAuthorizationRequired`].
    pub const POUR_AUTH_REQUIRED_CODE: &'static str = "BEADS_POUR_AUTH_REQUIRED";

    /// Stable code for [`BeadComposeError::PourAuthorizationInvalid`].
    pub const POUR_AUTH_INVALID_CODE: &'static str = "BEADS_POUR_AUTH_INVALID";

    /// Stable code for [`BeadComposeError::BdUnavailable`].
    pub const BD_UNAVAILABLE_CODE: &'static str = "BEADS_BD_UNAVAILABLE";

    /// Stable code for [`BeadComposeError::ProcessArgumentInvalid`].
    pub const PROCESS_ARGUMENT_INVALID_CODE: &'static str = "BEADS_PROCESS_ARGUMENT_INVALID";

    /// Stable code for [`BeadComposeError::ProcessOutputLimitExceeded`].
    pub const PROCESS_OUTPUT_LIMIT_CODE: &'static str = "BEADS_PROCESS_OUTPUT_LIMIT";

    /// Stable code for [`BeadComposeError::RenderFailed`].
    pub const RENDER_FAILED_CODE: &'static str = "BEADS_RENDER_FAILED";

    /// Stable code for [`BeadComposeError::CookFailed`].
    pub const COOK_FAILED_CODE: &'static str = "BEADS_COOK_FAILED";

    /// Stable code for [`BeadComposeError::ActiveRegistryResolutionFailed`].
    pub const WHERE_FAILED_CODE: &'static str = "BEADS_WHERE_FAILED";

    /// Stable code for [`BeadComposeError::FormulaOutsideActiveRegistry`].
    pub const FORMULA_OUTSIDE_ACTIVE_REGISTRY_CODE: &'static str =
        "BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY";

    /// Stable code for [`BeadComposeError::FormulaRegistryAmbiguous`].
    pub const FORMULA_REGISTRY_AMBIGUOUS_CODE: &'static str = "BEADS_FORMULA_REGISTRY_AMBIGUOUS";

    /// Stable code for [`BeadComposeError::PreviewPourFailed`].
    pub const PREVIEW_POUR_FAILED_CODE: &'static str = "BEADS_PREVIEW_POUR_FAILED";

    /// Stable code for [`BeadComposeError::PourFailed`].
    pub const POUR_FAILED_CODE: &'static str = "BEADS_POUR_FAILED";

    /// Stable code for [`BeadComposeError::GraphParentNotFound`].
    pub const GRAPH_PARENT_NOT_FOUND_CODE: &'static str = "BEADS_GRAPH_PARENT_NOT_FOUND";

    /// Stable code for [`BeadComposeError::GraphIdInvalid`].
    pub const GRAPH_ID_INVALID_CODE: &'static str = "BEADS_GRAPH_ID_INVALID";

    /// Stable code for [`BeadComposeError::GraphScopeMismatch`].
    pub const GRAPH_SCOPE_MISMATCH_CODE: &'static str = "BEADS_GRAPH_SCOPE_MISMATCH";

    /// Stable code for [`BeadComposeError::GraphFormulaUnsupported`].
    pub const GRAPH_FORMULA_UNSUPPORTED_CODE: &'static str = "BEADS_GRAPH_FORMULA_UNSUPPORTED";

    /// Stable code for [`BeadComposeError::GraphRelationInvalid`].
    pub const GRAPH_RELATION_INVALID_CODE: &'static str = "BEADS_GRAPH_RELATION_INVALID";

    /// Stable code for [`BeadComposeError::GraphConflict`].
    pub const GRAPH_CONFLICT_CODE: &'static str = "BEADS_GRAPH_CONFLICT";

    /// Stable code for [`BeadComposeError::GraphEdgeConflict`].
    pub const GRAPH_EDGE_CONFLICT_CODE: &'static str = "BEADS_GRAPH_EDGE_CONFLICT";

    /// Stable code for [`BeadComposeError::GraphEdgeMissing`].
    pub const GRAPH_EDGE_MISSING_CODE: &'static str = "BEADS_GRAPH_EDGE_MISSING";

    /// Stable code for [`BeadComposeError::GraphReadFailed`].
    pub const GRAPH_READ_FAILED_CODE: &'static str = "BEADS_GRAPH_READ_FAILED";

    /// Stable code for [`BeadComposeError::GraphApplyFailed`].
    pub const GRAPH_APPLY_FAILED_CODE: &'static str = "BEADS_GRAPH_APPLY_FAILED";

    /// Stable code for [`BeadComposeError::GraphApplyUnconfirmed`].
    pub const GRAPH_APPLY_UNCONFIRMED_CODE: &'static str = "BEADS_GRAPH_APPLY_UNCONFIRMED";

    /// Stable code an adapter reports when it cannot deserialize a receipt
    /// returned by this library.
    pub const RECEIPT_DESERIALIZATION_FAILED_CODE: &'static str =
        "BEADS_RECEIPT_DESERIALIZATION_FAILED";

    /// Stable code an adapter reports when it cannot serialize a value it is
    /// returning to its caller (a receipt, graph or request field).
    pub const OUTPUT_SERIALIZATION_FAILED_CODE: &'static str = "BEADS_OUTPUT_SERIALIZATION_FAILED";

    /// Stable code for [`BeadComposeError::GraphDirty`].
    pub const GRAPH_DIRTY_CODE: &'static str = "BEADS_GRAPH_DIRTY";

    /// Stable code for [`BeadComposeError::GraphDirtyUnknown`].
    pub const GRAPH_DIRTY_UNKNOWN_CODE: &'static str = "BEADS_GRAPH_DIRTY_UNKNOWN";

    /// Stable code for [`BeadComposeError::GraphApplyPartial`].
    pub const GRAPH_APPLY_PARTIAL_CODE: &'static str = "BEADS_GRAPH_APPLY_PARTIAL";

    /// Every `BEADS_GRAPH_*` code, in ADR-0023 table order.
    pub const GRAPH_CODES: &'static [&'static str] = &[
        Self::GRAPH_PARENT_NOT_FOUND_CODE,
        Self::GRAPH_ID_INVALID_CODE,
        Self::GRAPH_SCOPE_MISMATCH_CODE,
        Self::GRAPH_FORMULA_UNSUPPORTED_CODE,
        Self::GRAPH_RELATION_INVALID_CODE,
        Self::GRAPH_CONFLICT_CODE,
        Self::GRAPH_EDGE_CONFLICT_CODE,
        Self::GRAPH_EDGE_MISSING_CODE,
        Self::GRAPH_READ_FAILED_CODE,
        Self::GRAPH_APPLY_FAILED_CODE,
        Self::GRAPH_APPLY_UNCONFIRMED_CODE,
        Self::GRAPH_DIRTY_CODE,
        Self::GRAPH_DIRTY_UNKNOWN_CODE,
        Self::GRAPH_APPLY_PARTIAL_CODE,
    ];
}

impl BeadCode {
    pub(super) const REQUEST_READ_FAILED: Self = Self {
        code: BeadComposeError::REQUEST_READ_FAILED_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "could not read Beads request `{path}`: {source}; check that the request path exists and is a readable UTF-8 file",
        recovery: Some(
            "Check that the request path names an existing UTF-8 JSON file and that you have permission to read it.",
        ),
    };
    pub(super) const DIRECT_REQUEST_INVALID: Self = Self {
        code: BeadComposeError::DIRECT_REQUEST_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid direct-pour request: {value}",
        recovery: None,
    };
    pub(super) const DIRECT_STAGING_FAILED: Self = Self {
        code: BeadComposeError::DIRECT_STAGING_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "cannot prepare private formula staging at `{path}`: {source}; check directory permissions",
        recovery: Some(
            "Check the reported path, source includes, and filesystem permissions, then retry.",
        ),
    };
    pub(super) const DIRECT_SOURCE_FAILED: Self = Self {
        code: BeadComposeError::DIRECT_SOURCE_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "cannot locate formula source `{path}`: {source}; check the source path and permissions",
        recovery: Some(
            "Check the reported path, source includes, and filesystem permissions, then retry.",
        ),
    };
    pub(super) const DIRECT_SNAPSHOT_FAILED: Self = Self {
        code: BeadComposeError::DIRECT_SNAPSHOT_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "cannot snapshot formula source `{path}`: {source}; check source includes and destination permissions",
        recovery: Some(
            "Check the reported path, source includes, and filesystem permissions, then retry.",
        ),
    };
    pub(super) const REQUEST_DESERIALIZATION_FAILED: Self = Self {
        code: BeadComposeError::REQUEST_DESERIALIZATION_FAILED_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid Beads composition request: {value}",
        recovery: None,
    };
    pub(super) const RELATION_ENDPOINT_INVALID: Self = Self {
        code: BeadComposeError::RELATION_ENDPOINT_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "endpoint `{value}` must have a step: or bead: prefix (ADR-0023)",
        recovery: None,
    };
    pub(super) const RELATION_RULE_INVALID: Self = Self {
        code: BeadComposeError::RELATION_RULE_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid relation rules in `{path}` ({reason}): {detail}",
        recovery: Some(
            "Correct the named relation sidecar or supply the required Beads variables, then retry.",
        ),
    };
    pub(super) const UNKNOWN_SCHEMA: Self = Self {
        code: BeadComposeError::UNKNOWN_SCHEMA_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "unsupported Beads composition schema `{value}`",
        recovery: None,
    };
    pub(super) const FORMULA_NOT_FILE: Self = Self {
        code: BeadComposeError::FORMULA_NOT_FILE_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "formula path is not a file: {path}",
        recovery: None,
    };
    pub(super) const FORMULA_EXTENSION_UNSUPPORTED: Self = Self {
        code: BeadComposeError::FORMULA_EXTENSION_UNSUPPORTED_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "unsupported formula extension: {path}",
        recovery: None,
    };
    pub(super) const TEMPLATE_PATH_INVALID: Self = Self {
        code: BeadComposeError::TEMPLATE_PATH_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid template path: {path}",
        recovery: None,
    };
    pub(super) const OUTPUT_PATH_INVALID: Self = Self {
        code: BeadComposeError::OUTPUT_PATH_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid rendered_formula output path `{path}`: {rule}",
        recovery: Some(
            "Choose a rendered_formula path whose parent directory exists inside working_directory.",
        ),
    };
    pub(super) const GRAPH_PLAN_PATH_INVALID: Self = Self {
        code: BeadComposeError::OUTPUT_PATH_INVALID_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Repour),
        message: "invalid graph plan output path `{path}`: {rule}",
        recovery: Some("Choose a writable graph plan path beside rendered_formula."),
    };
    pub(super) const TEMPLATE_OUTSIDE_WORKING_DIR: Self = Self {
        code: BeadComposeError::TEMPLATE_OUTSIDE_WORKING_DIR_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "template path escapes working directory: {path}",
        recovery: None,
    };
    pub(super) const OUTPUT_OUTSIDE_WORKING_DIR: Self = Self {
        code: BeadComposeError::OUTPUT_OUTSIDE_WORKING_DIR_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "output path escapes working directory: {path}",
        recovery: None,
    };
    pub(super) const OUTPUT_PATH_SYMLINK: Self = Self {
        code: BeadComposeError::OUTPUT_PATH_SYMLINK_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "rendered output path is a symbolic link: {path}",
        recovery: None,
    };
    pub(super) const PATH_NOT_UTF8: Self = Self {
        code: BeadComposeError::PATH_NOT_UTF8_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "Beads composition paths must be valid UTF-8: {path}",
        recovery: None,
    };
    pub(super) const VARIABLE_KEY_INVALID: Self = Self {
        code: BeadComposeError::VARIABLE_KEY_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid Beads variable key `{value}`",
        recovery: None,
    };
    pub(super) const VARIABLE_KEY_DUPLICATE: Self = Self {
        code: BeadComposeError::VARIABLE_KEY_DUPLICATE_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "duplicate Beads variable key `{value}`",
        recovery: None,
    };
    pub(super) const VARIABLE_VALUE_INVALID: Self = Self {
        code: BeadComposeError::VARIABLE_VALUE_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "invalid Beads variable value for `{key}`: {value}",
        recovery: None,
    };
    pub(super) const FORMULA_NAME_REQUIRED: Self = Self {
        code: BeadComposeError::FORMULA_NAME_REQUIRED_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "formula name is required for pour operations",
        recovery: None,
    };
    pub(super) const POUR_AUTH_REQUIRED: Self = Self {
        code: BeadComposeError::POUR_AUTH_REQUIRED_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "persistent Beads creation requires explicit authorization",
        recovery: None,
    };
    pub(super) const POUR_AUTH_INVALID: Self = Self {
        code: BeadComposeError::POUR_AUTH_INVALID_CODE,
        class: BeadErrorClass::Request,
        stage: None,
        message: "persistent Beads creation authorization is invalid",
        recovery: None,
    };
    pub(super) const BD_UNAVAILABLE: Self = Self {
        code: BeadComposeError::BD_UNAVAILABLE_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Validate),
        message: "Beads executable is unavailable: {path}",
        recovery: None,
    };
    pub(super) const BD_CAPTURE_FAILED: Self = Self {
        code: BeadComposeError::BD_CAPTURE_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Validate),
        message: "failed to capture Beads process `{executable}`: {source}",
        recovery: None,
    };
    pub(super) const PROCESS_ARGUMENT_INVALID: Self = Self {
        code: BeadComposeError::PROCESS_ARGUMENT_INVALID_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Validate),
        message: "invalid argument for Beads executable `{executable}`: {message}",
        recovery: None,
    };
    pub(super) const PROCESS_OUTPUT_LIMIT: Self = Self {
        code: BeadComposeError::PROCESS_OUTPUT_LIMIT_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "Beads {stage} output exceeded the {limit_bytes}-byte capture limit",
        recovery: None,
    };
    pub(super) const RENDER_FAILED: Self = Self {
        code: BeadComposeError::RENDER_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Render),
        message: "formula rendering failed: {value}",
        recovery: None,
    };
    pub(super) const COOK_FAILED: Self = Self {
        code: BeadComposeError::COOK_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Validate),
        message: "Beads formula validation failed: {cause}",
        recovery: None,
    };
    pub(super) const WHERE_FAILED: Self = Self {
        code: BeadComposeError::WHERE_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::ResolveActiveRegistry),
        message: "active Beads registry resolution failed",
        recovery: None,
    };
    pub(super) const FORMULA_OUTSIDE_ACTIVE_REGISTRY: Self = Self {
        code: BeadComposeError::FORMULA_OUTSIDE_ACTIVE_REGISTRY_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::ResolveActiveRegistry),
        message: "formula is outside the active Beads registry: {path}",
        recovery: None,
    };
    pub(super) const FORMULA_REGISTRY_AMBIGUOUS: Self = Self {
        code: BeadComposeError::FORMULA_REGISTRY_AMBIGUOUS_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::ResolveActiveRegistry),
        message: "active Beads registry has ambiguous formula `{value}`",
        recovery: None,
    };
    pub(super) const PREVIEW_POUR_FAILED: Self = Self {
        code: BeadComposeError::PREVIEW_POUR_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::PreviewPour),
        message: "Beads pour preview failed",
        recovery: None,
    };
    pub(super) const POUR_FAILED: Self = Self {
        code: BeadComposeError::POUR_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Pour),
        message: "persistent Beads pour failed",
        recovery: None,
    };
    pub(super) const GRAPH_PARENT_NOT_FOUND: Self = Self {
        code: BeadComposeError::GRAPH_PARENT_NOT_FOUND_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph parent `{parent}` does not exist; create it or name an existing bead",
        recovery: Some("Create the parent or name an existing bead."),
    };
    pub(super) const GRAPH_ID_INVALID: Self = Self {
        code: BeadComposeError::GRAPH_ID_INVALID_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Validate),
        message: "invalid graph {field} `{value}`; follow ADR-0023: {rule}",
        recovery: Some("Correct the identifier according to the named field's grammar."),
    };
    pub(super) const GRAPH_SCOPE_MISMATCH: Self = Self {
        code: BeadComposeError::GRAPH_SCOPE_MISMATCH_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph scope {field} disagrees with `{value}`; make compose_variables agree with the top-level parent/ref",
        recovery: Some("Make compose_variables agree with the top-level parent and ref."),
    };
    pub(super) const GRAPH_FORMULA_UNSUPPORTED: Self = Self {
        code: BeadComposeError::GRAPH_FORMULA_UNSUPPORTED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "unsupported graph formula: {reason}; express the construct in the template or use registry pour",
        recovery: Some("Express the unsupported construct in the template or use registry pour."),
    };
    pub(super) const GRAPH_RELATION_INVALID: Self = Self {
        code: BeadComposeError::GRAPH_RELATION_INVALID_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "invalid graph relation {index}: {reason}; correct the relation",
        recovery: Some("Correct the relation at the reported zero-based index."),
    };
    pub(super) const GRAPH_CONFLICT: Self = Self {
        code: BeadComposeError::GRAPH_CONFLICT_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph bead `{id}` conflicts: {reason}; inspect its ownership or use a new ref",
        recovery: Some("Inspect the named bead ownership or use a new ref."),
    };
    pub(super) const GRAPH_PLAN_CHANGED: Self = Self {
        code: BeadComposeError::GRAPH_CONFLICT_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Repour),
        message: "graph plan changed ({reason}): {changes}; run sc-compose bead repour to apply these changes",
        recovery: Some(
            "The existing graph conflicts because {reason}: {changes}. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision.",
        ),
    };
    pub(super) const GRAPH_EDGE_CONFLICT: Self = Self {
        code: BeadComposeError::GRAPH_EDGE_CONFLICT_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph edge {from} -> {to} has type `{existing}`, requested `{requested}`; inspect the edge or change the relation",
        recovery: Some("Inspect the existing edge or change the relation."),
    };
    pub(super) const GRAPH_EDGE_MISSING: Self = Self {
        code: BeadComposeError::GRAPH_EDGE_MISSING_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph edges missing; repair then retry: {commands}",
        recovery: Some(
            "For each missing edge, run bd dep add <from> <to> --type <type>, then retry.",
        ),
    };
    pub(super) const GRAPH_READ_FAILED: Self = Self {
        code: BeadComposeError::GRAPH_READ_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph read failed ({status}): {cause}; {command}; fix bd and retry, nothing was written",
        recovery: Some(
            "Fix the bd read or preview failure and retry; no graph write was attempted.",
        ),
    };
    pub(super) const GRAPH_DIRTY: Self = Self {
        code: BeadComposeError::GRAPH_DIRTY_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Repour),
        message: "database has uncommitted changes; run bd dolt commit or use --allow-uncommitted",
        recovery: Some("Run bd dolt commit or use --allow-uncommitted."),
    };
    pub(super) const GRAPH_DIRTY_UNKNOWN: Self = Self {
        code: BeadComposeError::GRAPH_DIRTY_UNKNOWN_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Repour),
        message: "database cleanliness is unknown: {cause}; run bd dolt commit or use --allow-uncommitted",
        recovery: Some("Run bd dolt commit or use --allow-uncommitted."),
    };
    pub(super) const GRAPH_APPLY_PARTIAL: Self = Self {
        code: BeadComposeError::GRAPH_APPLY_PARTIAL_CODE,
        class: BeadErrorClass::Execution,
        stage: Some(BeadStage::Repour),
        message: "graph apply partially completed: {details}; reconcile and rerun repour",
        recovery: Some("Fix bd and rerun repour to complete the remaining changes."),
    };
    pub(super) const GRAPH_APPLY_FAILED: Self = Self {
        code: BeadComposeError::GRAPH_APPLY_FAILED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph apply failed ({status}): {cause}; {command}; {recovery}",
        recovery: None,
    };
    pub(super) const GRAPH_APPLY_UNCONFIRMED: Self = Self {
        code: BeadComposeError::GRAPH_APPLY_UNCONFIRMED_CODE,
        class: BeadErrorClass::Execution,
        stage: None,
        message: "graph apply unconfirmed: {cause}; {command}; bd exited 0, so beads may have been created; {reconcile}",
        recovery: Some(
            "bd exited 0, so beads may have been created. Reconcile before pouring again: run bd show on the listed ids (bd list when none are listed); a retry can create a second molecule.",
        ),
    };

    /// Every row, in registry order.
    #[cfg(test)]
    pub(super) const ALL: &'static [Self] = &[
        Self::REQUEST_READ_FAILED,
        Self::DIRECT_REQUEST_INVALID,
        Self::DIRECT_STAGING_FAILED,
        Self::DIRECT_SOURCE_FAILED,
        Self::DIRECT_SNAPSHOT_FAILED,
        Self::REQUEST_DESERIALIZATION_FAILED,
        Self::RELATION_ENDPOINT_INVALID,
        Self::RELATION_RULE_INVALID,
        Self::UNKNOWN_SCHEMA,
        Self::FORMULA_NOT_FILE,
        Self::FORMULA_EXTENSION_UNSUPPORTED,
        Self::TEMPLATE_PATH_INVALID,
        Self::OUTPUT_PATH_INVALID,
        Self::GRAPH_PLAN_PATH_INVALID,
        Self::TEMPLATE_OUTSIDE_WORKING_DIR,
        Self::OUTPUT_OUTSIDE_WORKING_DIR,
        Self::OUTPUT_PATH_SYMLINK,
        Self::PATH_NOT_UTF8,
        Self::VARIABLE_KEY_INVALID,
        Self::VARIABLE_KEY_DUPLICATE,
        Self::VARIABLE_VALUE_INVALID,
        Self::FORMULA_NAME_REQUIRED,
        Self::POUR_AUTH_REQUIRED,
        Self::POUR_AUTH_INVALID,
        Self::BD_UNAVAILABLE,
        Self::BD_CAPTURE_FAILED,
        Self::PROCESS_ARGUMENT_INVALID,
        Self::PROCESS_OUTPUT_LIMIT,
        Self::RENDER_FAILED,
        Self::COOK_FAILED,
        Self::WHERE_FAILED,
        Self::FORMULA_OUTSIDE_ACTIVE_REGISTRY,
        Self::FORMULA_REGISTRY_AMBIGUOUS,
        Self::PREVIEW_POUR_FAILED,
        Self::POUR_FAILED,
        Self::GRAPH_PARENT_NOT_FOUND,
        Self::GRAPH_ID_INVALID,
        Self::GRAPH_SCOPE_MISMATCH,
        Self::GRAPH_FORMULA_UNSUPPORTED,
        Self::GRAPH_RELATION_INVALID,
        Self::GRAPH_CONFLICT,
        Self::GRAPH_PLAN_CHANGED,
        Self::GRAPH_EDGE_CONFLICT,
        Self::GRAPH_EDGE_MISSING,
        Self::GRAPH_READ_FAILED,
        Self::GRAPH_DIRTY,
        Self::GRAPH_DIRTY_UNKNOWN,
        Self::GRAPH_APPLY_PARTIAL,
        Self::GRAPH_APPLY_FAILED,
        Self::GRAPH_APPLY_UNCONFIRMED,
    ];
}
