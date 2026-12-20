//! The `BEADS_*` code table: classes, wire codes, messages and recovery hints.
//!
//! One row per condition. `BEADS_GRAPH_PLAN_PATH_INVALID` and
//! `BEADS_GRAPH_PLAN_CHANGED` are second rows of an existing wire code
//! (`shares`), so they keep their own class, message and recovery.

sc_error::error_codes! {
    classes { REQUEST, EXECUTION, ADAPTER }
    BEADS_REQUEST_READ_FAILED as beads_request_read_failed(path, source) => REQUEST, Error,
        "could not read Beads request `{path}`: {source}; check that the request path exists and is a readable UTF-8 file",
        "Check that the request path names an existing UTF-8 JSON file and that you have permission to read it.";
    BEADS_DIRECT_REQUEST_INVALID as beads_direct_request_invalid(message) => REQUEST, Error,
        "invalid direct-pour request: {message}", "";
    BEADS_DIRECT_STAGING_FAILED as beads_direct_staging_failed(path, source) => EXECUTION, Error,
        "cannot prepare private formula staging at `{path}`: {source}; check directory permissions",
        "Check the reported path, source includes, and filesystem permissions, then retry.";
    BEADS_DIRECT_SOURCE_FAILED as beads_direct_source_failed(path, source) => EXECUTION, Error,
        "cannot locate formula source `{path}`: {source}; check the source path and permissions",
        "Check the reported path, source includes, and filesystem permissions, then retry.";
    BEADS_DIRECT_SNAPSHOT_FAILED as beads_direct_snapshot_failed(path, source) => EXECUTION, Error,
        "cannot snapshot formula source `{path}`: {source}; check source includes and destination permissions",
        "Check the reported path, source includes, and filesystem permissions, then retry.";
    BEADS_REQUEST_DESERIALIZATION_FAILED as beads_request_deserialization_failed(message) => REQUEST, Error,
        "invalid Beads composition request: {message}", "";
    BEADS_RELATION_ENDPOINT_INVALID as beads_relation_endpoint_invalid(value) => REQUEST, Error,
        "endpoint `{value}` must have a step: or bead: prefix (ADR-0023)", "";
    BEADS_RELATION_RULE_INVALID as beads_relation_rule_invalid(path, reason, detail) => REQUEST, Error,
        "invalid relation rules in `{path}` ({reason}): {detail}",
        "Correct the named relation sidecar or supply the required Beads variables, then retry.";
    BEADS_UNKNOWN_SCHEMA as beads_unknown_schema(actual) => REQUEST, Error,
        "unsupported Beads composition schema `{actual}`", "";
    BEADS_FORMULA_NOT_FILE as beads_formula_not_file(path) => REQUEST, Error,
        "formula path is not a file: {path}", "";
    BEADS_FORMULA_EXTENSION_UNSUPPORTED as beads_formula_extension_unsupported(path) => REQUEST, Error,
        "unsupported formula extension: {path}", "";
    BEADS_TEMPLATE_PATH_INVALID as beads_template_path_invalid(path) => REQUEST, Error,
        "invalid template path: {path}", "";
    BEADS_OUTPUT_PATH_INVALID as beads_output_path_invalid(path, rule) => REQUEST, Error,
        "invalid rendered_formula output path `{path}`: {rule}",
        "Choose a rendered_formula path whose parent directory exists inside working_directory.";
    BEADS_GRAPH_PLAN_PATH_INVALID as beads_graph_plan_path_invalid(path, rule) shares BEADS_OUTPUT_PATH_INVALID
        => EXECUTION, Error, "invalid graph plan output path `{path}`: {rule}",
        "Choose a writable graph plan path beside rendered_formula.";
    BEADS_TEMPLATE_OUTSIDE_WORKING_DIR as beads_template_outside_working_dir(path) => REQUEST, Error,
        "template path escapes working directory: {path}", "";
    BEADS_OUTPUT_OUTSIDE_WORKING_DIR as beads_output_outside_working_dir(path) => REQUEST, Error,
        "output path escapes working directory: {path}", "";
    BEADS_OUTPUT_PATH_SYMLINK as beads_output_path_symlink(path) => REQUEST, Error,
        "rendered output path is a symbolic link: {path}", "";
    BEADS_PATH_NOT_UTF8 as beads_path_not_utf8(path) => REQUEST, Error,
        "Beads composition paths must be valid UTF-8: {path}", "";
    BEADS_VARIABLE_KEY_INVALID as beads_variable_key_invalid(key) => REQUEST, Error,
        "invalid Beads variable key `{key}`", "";
    BEADS_VARIABLE_KEY_DUPLICATE as beads_variable_key_duplicate(key) => REQUEST, Error,
        "duplicate Beads variable key `{key}`", "";
    BEADS_VARIABLE_VALUE_INVALID as beads_variable_value_invalid(key, value) => REQUEST, Error,
        "invalid Beads variable value for `{key}`: {value}", "";
    BEADS_FORMULA_NAME_REQUIRED as beads_formula_name_required() => REQUEST, Error,
        "formula name is required for pour operations", "";
    BEADS_POUR_AUTH_REQUIRED as beads_pour_auth_required() => REQUEST, Error,
        "persistent Beads creation requires explicit authorization", "";
    BEADS_POUR_AUTH_INVALID as beads_pour_auth_invalid() => REQUEST, Error,
        "persistent Beads creation authorization is invalid", "";
    BEADS_BD_UNAVAILABLE as beads_bd_unavailable(executable) => EXECUTION, Error,
        "Beads executable is unavailable: {executable}", "";
    BEADS_BD_CAPTURE_FAILED as beads_bd_capture_failed(executable, source) => EXECUTION, Error,
        "failed to capture Beads process `{executable}`: {source}", "";
    BEADS_PROCESS_ARGUMENT_INVALID as beads_process_argument_invalid(executable, message) => EXECUTION, Error,
        "invalid argument for Beads executable `{executable}`: {message}", "";
    BEADS_PROCESS_OUTPUT_LIMIT as beads_process_output_limit(stage, limit_bytes) => EXECUTION, Error,
        "Beads {stage} output exceeded the {limit_bytes}-byte capture limit", "";
    BEADS_RENDER_FAILED as beads_render_failed(message) => EXECUTION, Error,
        "formula rendering failed: {message}", "";
    BEADS_COOK_FAILED as beads_cook_failed(cause) => EXECUTION, Error,
        "Beads formula validation failed: {cause}", "";
    BEADS_WHERE_FAILED as beads_where_failed() => EXECUTION, Error,
        "active Beads registry resolution failed", "";
    BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY as beads_formula_outside_active_registry(path) => EXECUTION, Error,
        "formula is outside the active Beads registry: {path}", "";
    BEADS_FORMULA_REGISTRY_AMBIGUOUS as beads_formula_registry_ambiguous(formula_name) => EXECUTION, Error,
        "active Beads registry has ambiguous formula `{formula_name}`", "";
    BEADS_PREVIEW_POUR_FAILED as beads_preview_pour_failed() => EXECUTION, Error,
        "Beads pour preview failed", "";
    BEADS_POUR_FAILED as beads_pour_failed() => EXECUTION, Error,
        "persistent Beads pour failed", "";
    BEADS_GRAPH_PARENT_NOT_FOUND as beads_graph_parent_not_found(parent) => EXECUTION, Error,
        "graph parent `{parent}` does not exist; create it or name an existing bead",
        "Create the parent or name an existing bead.";
    BEADS_GRAPH_ID_INVALID as beads_graph_id_invalid(field, value, rule) => EXECUTION, Error,
        "invalid graph {field} `{value}`; follow ADR-0023: {rule}",
        "Correct the identifier according to the named field's grammar.";
    BEADS_GRAPH_SCOPE_MISMATCH as beads_graph_scope_mismatch(field, value) => EXECUTION, Error,
        "graph scope {field} disagrees with `{value}`; make compose_variables agree with the top-level parent/ref",
        "Make compose_variables agree with the top-level parent and ref.";
    BEADS_GRAPH_FORMULA_UNSUPPORTED as beads_graph_formula_unsupported(reason) => EXECUTION, Error,
        "unsupported graph formula: {reason}; express the construct in the template or use registry pour",
        "Express the unsupported construct in the template or use registry pour.";
    BEADS_GRAPH_RELATION_INVALID as beads_graph_relation_invalid(index, reason) => EXECUTION, Error,
        "invalid graph relation {index}: {reason}; correct the relation",
        "Correct the relation at the reported zero-based index.";
    BEADS_GRAPH_CONFLICT as beads_graph_conflict(id, reason) => EXECUTION, Error,
        "graph bead `{id}` conflicts: {reason}; inspect its ownership or use a new ref",
        "Inspect the named bead ownership or use a new ref.";
    BEADS_GRAPH_PLAN_CHANGED as beads_graph_plan_changed(reason, changes) shares BEADS_GRAPH_CONFLICT
        => EXECUTION, Error,
        "graph plan changed ({reason}): {changes}; run sc-compose bead repour to apply these changes",
        "The existing graph conflicts because {reason}: {changes}. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision.";
    BEADS_GRAPH_EDGE_CONFLICT as beads_graph_edge_conflict(from, to, existing, requested) => EXECUTION, Error,
        "graph edge {from} -> {to} has type `{existing}`, requested `{requested}`; inspect the edge or change the relation",
        "Inspect the existing edge or change the relation.";
    BEADS_GRAPH_EDGE_MISSING as beads_graph_edge_missing(commands) => EXECUTION, Error,
        "graph edges missing; repair then retry: {commands}",
        "For each missing edge, run bd dep add <from> <to> --type <type>, then retry.";
    BEADS_GRAPH_READ_FAILED as beads_graph_read_failed(command, status, cause) => EXECUTION, Error,
        "graph read failed ({status}): {cause}; {command}; fix bd and retry, nothing was written",
        "Fix the bd read or preview failure and retry; no graph write was attempted.";
    BEADS_GRAPH_DIRTY as beads_graph_dirty() => EXECUTION, Error,
        "database has uncommitted changes; run bd dolt commit or use --allow-uncommitted.",
        "Run bd dolt commit or use --allow-uncommitted.";
    BEADS_GRAPH_DIRTY_UNKNOWN as beads_graph_dirty_unknown(cause) => EXECUTION, Error,
        "database cleanliness is unknown: {cause}; run bd dolt commit or use --allow-uncommitted.",
        "Run bd dolt commit or use --allow-uncommitted.";
    BEADS_GRAPH_APPLY_PARTIAL as beads_graph_apply_partial(details, recovery) => EXECUTION, Error,
        "graph apply partially completed: {details}; reconcile and rerun repour", "{recovery}";
    BEADS_GRAPH_APPLY_FAILED as beads_graph_apply_failed(command, status, cause, recovery) => EXECUTION, Error,
        "graph apply failed ({status}): {cause}; {command}; {recovery}", "{recovery}";
    BEADS_GRAPH_APPLY_UNCONFIRMED as beads_graph_apply_unconfirmed(command, cause, reconcile) => EXECUTION, Error,
        "graph apply unconfirmed: {cause}; {command}; bd exited 0, so beads may have been created; {reconcile}",
        "bd exited 0, so beads may have been created. Reconcile before pouring again: run bd show on the listed ids (bd list when none are listed); a retry can create a second molecule.";
    BEADS_RECEIPT_DESERIALIZATION_FAILED as beads_receipt_deserialization_failed(detail) => ADAPTER, Error,
        "{detail}", "", description = "An adapter could not deserialize a receipt returned by this library.";
    BEADS_OUTPUT_SERIALIZATION_FAILED as beads_output_serialization_failed(detail) => ADAPTER, Error,
        "{detail}", "", description = "An adapter could not serialize a value it returns to its caller.";
}

/// Every `BEADS_GRAPH_*` code, in ADR-0023 table order.
pub const GRAPH_CODES: &[sc_error::Code] = &[
    BEADS_GRAPH_PARENT_NOT_FOUND,
    BEADS_GRAPH_ID_INVALID,
    BEADS_GRAPH_SCOPE_MISMATCH,
    BEADS_GRAPH_FORMULA_UNSUPPORTED,
    BEADS_GRAPH_RELATION_INVALID,
    BEADS_GRAPH_CONFLICT,
    BEADS_GRAPH_EDGE_CONFLICT,
    BEADS_GRAPH_EDGE_MISSING,
    BEADS_GRAPH_READ_FAILED,
    BEADS_GRAPH_APPLY_FAILED,
    BEADS_GRAPH_APPLY_UNCONFIRMED,
    BEADS_GRAPH_DIRTY,
    BEADS_GRAPH_DIRTY_UNKNOWN,
    BEADS_GRAPH_APPLY_PARTIAL,
];
