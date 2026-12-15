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

bead_codes! {
    REQUEST_READ_FAILED = REQUEST_READ_FAILED_CODE, Request;
    DIRECT_REQUEST_INVALID = DIRECT_REQUEST_INVALID_CODE, Request;
    DIRECT_STAGING_FAILED = DIRECT_STAGING_FAILED_CODE, Execution;
    DIRECT_SOURCE_FAILED = DIRECT_SOURCE_FAILED_CODE, Execution;
    DIRECT_SNAPSHOT_FAILED = DIRECT_SNAPSHOT_FAILED_CODE, Execution;
    REQUEST_DESERIALIZATION_FAILED = REQUEST_DESERIALIZATION_FAILED_CODE, Request;
    RELATION_ENDPOINT_INVALID = RELATION_ENDPOINT_INVALID_CODE, Request;
    RELATION_RULE_INVALID = RELATION_RULE_INVALID_CODE, Request;
    UNKNOWN_SCHEMA = UNKNOWN_SCHEMA_CODE, Request;
    FORMULA_NOT_FILE = FORMULA_NOT_FILE_CODE, Request;
    FORMULA_EXTENSION_UNSUPPORTED = FORMULA_EXTENSION_UNSUPPORTED_CODE, Request;
    TEMPLATE_PATH_INVALID = TEMPLATE_PATH_INVALID_CODE, Request;
    OUTPUT_PATH_INVALID = OUTPUT_PATH_INVALID_CODE, Request;
    GRAPH_PLAN_PATH_INVALID = OUTPUT_PATH_INVALID_CODE, Execution, Repour;
    TEMPLATE_OUTSIDE_WORKING_DIR = TEMPLATE_OUTSIDE_WORKING_DIR_CODE, Request;
    OUTPUT_OUTSIDE_WORKING_DIR = OUTPUT_OUTSIDE_WORKING_DIR_CODE, Request;
    OUTPUT_PATH_SYMLINK = OUTPUT_PATH_SYMLINK_CODE, Request;
    PATH_NOT_UTF8 = PATH_NOT_UTF8_CODE, Request;
    VARIABLE_KEY_INVALID = VARIABLE_KEY_INVALID_CODE, Request;
    VARIABLE_KEY_DUPLICATE = VARIABLE_KEY_DUPLICATE_CODE, Request;
    VARIABLE_VALUE_INVALID = VARIABLE_VALUE_INVALID_CODE, Request;
    FORMULA_NAME_REQUIRED = FORMULA_NAME_REQUIRED_CODE, Request;
    POUR_AUTH_REQUIRED = POUR_AUTH_REQUIRED_CODE, Request;
    POUR_AUTH_INVALID = POUR_AUTH_INVALID_CODE, Request;
    BD_UNAVAILABLE = BD_UNAVAILABLE_CODE, Execution, Validate;
    BD_CAPTURE_FAILED = BD_CAPTURE_FAILED_CODE, Execution, Validate;
    PROCESS_ARGUMENT_INVALID = PROCESS_ARGUMENT_INVALID_CODE, Execution, Validate;
    PROCESS_OUTPUT_LIMIT = PROCESS_OUTPUT_LIMIT_CODE, Execution;
    RENDER_FAILED = RENDER_FAILED_CODE, Execution, Render;
    COOK_FAILED = COOK_FAILED_CODE, Execution, Validate;
    WHERE_FAILED = WHERE_FAILED_CODE, Execution, ResolveActiveRegistry;
    FORMULA_OUTSIDE_ACTIVE_REGISTRY = FORMULA_OUTSIDE_ACTIVE_REGISTRY_CODE, Execution, ResolveActiveRegistry;
    FORMULA_REGISTRY_AMBIGUOUS = FORMULA_REGISTRY_AMBIGUOUS_CODE, Execution, ResolveActiveRegistry;
    PREVIEW_POUR_FAILED = PREVIEW_POUR_FAILED_CODE, Execution, PreviewPour;
    POUR_FAILED = POUR_FAILED_CODE, Execution, Pour;
    GRAPH_PARENT_NOT_FOUND = GRAPH_PARENT_NOT_FOUND_CODE, Execution;
    GRAPH_ID_INVALID = GRAPH_ID_INVALID_CODE, Execution, Validate;
    GRAPH_SCOPE_MISMATCH = GRAPH_SCOPE_MISMATCH_CODE, Execution;
    GRAPH_FORMULA_UNSUPPORTED = GRAPH_FORMULA_UNSUPPORTED_CODE, Execution;
    GRAPH_RELATION_INVALID = GRAPH_RELATION_INVALID_CODE, Execution;
    GRAPH_CONFLICT = GRAPH_CONFLICT_CODE, Execution;
    GRAPH_PLAN_CHANGED = GRAPH_CONFLICT_CODE, Execution, Repour;
    GRAPH_EDGE_CONFLICT = GRAPH_EDGE_CONFLICT_CODE, Execution;
    GRAPH_EDGE_MISSING = GRAPH_EDGE_MISSING_CODE, Execution;
    GRAPH_READ_FAILED = GRAPH_READ_FAILED_CODE, Execution;
    GRAPH_DIRTY = GRAPH_DIRTY_CODE, Execution, Repour;
    GRAPH_DIRTY_UNKNOWN = GRAPH_DIRTY_UNKNOWN_CODE, Execution, Repour;
    GRAPH_APPLY_PARTIAL = GRAPH_APPLY_PARTIAL_CODE, Execution, Repour;
    GRAPH_APPLY_FAILED = GRAPH_APPLY_FAILED_CODE, Execution;
    GRAPH_APPLY_UNCONFIRMED = GRAPH_APPLY_UNCONFIRMED_CODE, Execution;
}
