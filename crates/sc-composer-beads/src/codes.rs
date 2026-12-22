//! The `BEADS_*` code table: classes, wire codes, messages and recovery hints.
//!
//! One row per condition. `BEADS_GRAPH_PLAN_PATH_INVALID` and
//! `BEADS_GRAPH_PLAN_CHANGED` are second rows of an existing wire code
//! (`shares`), so they keep their own class, message and recovery.

sc_error::error_codes! {
    classes { REQUEST = "The Beads request, or its paths or variables, is not valid; nothing ran.", EXECUTION = "A step of the composition, or the bd process, failed.", ADAPTER = "An adapter could not convert a value passed to or from the library." }
    BEADS_REQUEST_READ_FAILED as beads_request_read_failed(path) => REQUEST, Error,
        "could not read Beads request `{path}`; check that the request path exists and is a readable UTF-8 file",
        "Check that the request path names an existing UTF-8 JSON file and that you have permission to read it.", description = "The Beads request file could not be read. Check that the path exists and is readable UTF-8.", details { stage: "request" };
    BEADS_DIRECT_REQUEST_INVALID as beads_direct_request_invalid(message) => REQUEST, Error,
        "invalid direct-pour request: {message}", "Correct the direct-pour request as the message describes.", description = "A direct-pour request names an unsupported operation or lacks a required field, such as a root for repour. Correct the request.", details { stage: "request" };
    BEADS_DIRECT_STAGING_FAILED as beads_direct_staging_failed(path) => EXECUTION, Error,
        "cannot prepare private formula staging at `{path}`; check directory permissions",
        "Check the reported path, source includes, and filesystem permissions, then retry.", description = "The private staging directory for the formula could not be prepared. Check directory permissions.";
    BEADS_DIRECT_SOURCE_FAILED as beads_direct_source_failed(path) => EXECUTION, Error,
        "cannot locate formula source `{path}`; check the source path and permissions",
        "Check the reported path, source includes, and filesystem permissions, then retry.", description = "The formula source could not be located. Check the source path and permissions.";
    BEADS_DIRECT_SNAPSHOT_FAILED as beads_direct_snapshot_failed(path) => EXECUTION, Error,
        "cannot snapshot formula source `{path}`; check source includes and destination permissions",
        "Check the reported path, source includes, and filesystem permissions, then retry.", description = "The formula source or its includes could not be copied into staging. Check source includes and destination permissions.";
    BEADS_REQUEST_DESERIALIZATION_FAILED as beads_request_deserialization_failed(message) => REQUEST, Error,
        "invalid Beads composition request: {message}", "Correct the Beads request JSON as the message describes.", description = "The Beads composition request does not match the request schema. Fix the request JSON.", details { stage: "request" };
    BEADS_RELATION_ENDPOINT_INVALID as beads_relation_endpoint_invalid(value) => REQUEST, Error,
        "endpoint `{value}` must have a step: or bead: prefix (ADR-0023)", "Prefix the endpoint with step: or bead:.", description = "A relation endpoint lacks a step: or bead: prefix. Add the prefix.", details { stage: "request" };
    BEADS_RELATION_RULE_INVALID as beads_relation_rule_invalid(path, reason, detail: "text" = "The underlying read or expansion error for the sidecar.") => REQUEST, Error,
        "invalid relation rules in `{path}` ({reason}): {detail}",
        "Correct the named relation sidecar or supply the required Beads variables, then retry.", description = "The relation-rule sidecar for the formula could not be read or expanded. Correct the sidecar or supply the Beads variables it needs.";
    BEADS_UNKNOWN_SCHEMA as beads_unknown_schema(actual) => REQUEST, Error,
        "unsupported Beads composition schema `{actual}`", "Set the request schema to a supported version.", description = "The request names a composition schema this library does not support. Use a supported schema version.", details { stage: "request" };
    BEADS_FORMULA_NOT_FILE as beads_formula_not_file(path) => REQUEST, Error,
        "formula path is not a file: {path}", "Point the formula path at a regular file.", description = "The formula path is not a regular file. Point it at the formula file.";
    BEADS_FORMULA_EXTENSION_UNSUPPORTED as beads_formula_extension_unsupported(path) => REQUEST, Error,
        "unsupported formula extension: {path}", "Use a formula file with a supported extension.", description = "The formula file has an unsupported extension. Use a supported formula extension.";
    BEADS_TEMPLATE_PATH_INVALID as beads_template_path_invalid(path) => REQUEST, Error,
        "invalid template path: {path}", "Check that the template path and its parent exist and are accessible from the working directory.", description = "The template path could not be normalized safely. Check that it names a path the working directory can reach.";
    BEADS_OUTPUT_PATH_INVALID as beads_output_path_invalid(path, rule) => REQUEST, Error,
        "invalid rendered_formula output path `{path}`: {rule}",
        "Choose a rendered_formula path whose parent directory exists inside working_directory.", description = "The rendered_formula output path could not be normalized. Choose a path whose parent directory exists inside the working directory.";
    BEADS_GRAPH_PLAN_PATH_INVALID as beads_graph_plan_path_invalid(path, rule) shares BEADS_OUTPUT_PATH_INVALID
        => EXECUTION, Error, "invalid graph plan output path `{path}`: {rule}",
        "Choose a writable graph plan path beside rendered_formula.", description = "The graph plan output path is not valid. Choose a writable path beside rendered_formula.", details { stage: "repour" };
    BEADS_TEMPLATE_OUTSIDE_WORKING_DIR as beads_template_outside_working_dir(path) => REQUEST, Error,
        "template path escapes working directory: {path}", "Move the template inside the working directory or an allowed root.", description = "The template path is outside both the working directory and every allowed root. Move the template inside the working directory or an allowed root.";
    BEADS_OUTPUT_OUTSIDE_WORKING_DIR as beads_output_outside_working_dir(path) => REQUEST, Error,
        "output path escapes working directory: {path}", "Keep the output path inside the working directory.", description = "The output path escapes the working directory. Keep the output inside it.";
    BEADS_OUTPUT_PATH_SYMLINK as beads_output_path_symlink(path) => REQUEST, Error,
        "rendered output path is a symbolic link: {path}", "Use a regular file path, not a symbolic link, for the rendered output.", description = "The rendered output path is a symbolic link, which is refused. Use a regular file path.";
    BEADS_PATH_NOT_UTF8 as beads_path_not_utf8(path) => REQUEST, Error,
        "Beads composition paths must be valid UTF-8: {path}", "Use paths that are valid UTF-8.", description = "A composition path is not valid UTF-8. Use UTF-8 paths.";
    BEADS_VARIABLE_KEY_INVALID as beads_variable_key_invalid(key) => REQUEST, Error,
        "invalid Beads variable key `{key}`", "Use a valid variable name as the key.", description = "A Beads variable key is not valid. Use a valid variable name.", details { stage: "request" };
    BEADS_VARIABLE_KEY_DUPLICATE as beads_variable_key_duplicate(key) => REQUEST, Error,
        "duplicate Beads variable key `{key}`", "Give each Beads variable key once.", description = "A Beads variable key is given more than once. Give each key once.", details { stage: "request" };
    BEADS_VARIABLE_VALUE_INVALID as beads_variable_value_invalid(key, value) => REQUEST, Error,
        "invalid Beads variable value for `{key}`: {value}", "Remove NUL characters from the named variable value.", description = "A Beads variable value is not valid for its key. Provide a supported value.";
    BEADS_FORMULA_NAME_REQUIRED as beads_formula_name_required() => REQUEST, Error,
        "formula name is required for pour operations", "Set formula_name in the request.", description = "A pour operation has no formula name. Set formula_name in the request.", details { stage: "request" };
    BEADS_POUR_AUTH_REQUIRED as beads_pour_auth_required() => REQUEST, Error,
        "persistent Beads creation requires explicit authorization", "Set pour_authorization to CreatePersistentBeads in the request.", description = "Creating persistent Beads requires explicit authorization, and none was given. Add the authorization.", details { stage: "request" };
    BEADS_POUR_AUTH_INVALID as beads_pour_auth_invalid() => REQUEST, Error,
        "persistent Beads creation authorization is invalid", "Set pour_authorization to CreatePersistentBeads.", description = "The pour authorization in the request is not the recognized value. Use CreatePersistentBeads.", details { stage: "request" };
    BEADS_BD_UNAVAILABLE as beads_bd_unavailable(executable) => EXECUTION, Error,
        "Beads executable is unavailable: {executable}", "Install bd, put it on PATH and make sure it is executable.", description = "The bd process could not be started: bd is not installed or not on PATH, or it could not be run for another reason such as permission denied. Install bd, fix PATH or fix permissions.", details { stage: "validate" };
    BEADS_BD_CAPTURE_FAILED as beads_bd_capture_failed(executable) => EXECUTION, Error,
        "failed to capture Beads process `{executable}`", "Check the Beads executable and its output streams, then rerun the command.", description = "The bd process started, but its output could not be captured. Check that bd runs normally and retry.", details { stage: "validate" };
    BEADS_PROCESS_ARGUMENT_INVALID as beads_process_argument_invalid(executable, message) => EXECUTION, Error,
        "invalid argument for Beads executable `{executable}`: {message}", "Remove unsupported bytes from the named argument and retry the Beads command.", description = "The operating system rejected an argument when starting the bd process, for example an argument it cannot pass. Correct the value named in the message.", details { stage: "validate" };
    BEADS_PROCESS_OUTPUT_LIMIT as beads_process_output_limit(stage, limit_bytes) => EXECUTION, Error,
        "Beads {stage} output exceeded the {limit_bytes}-byte capture limit", "Reduce the formula or graph output for the reported Beads stage and retry.", description = "A bd stage wrote more output than the capture limit allows. Reduce the output of the formula or graph.";
    BEADS_RENDER_FAILED as beads_render_failed(message) => EXECUTION, Error,
        "formula rendering failed{message}", "Correct the formula template or supply its missing variables, then retry rendering.", description = "Rendering the formula template failed. Fix the template or its variables.", details { stage: "render" };
    BEADS_COOK_FAILED as beads_cook_failed(cause) => EXECUTION, Error,
        "Beads formula validation failed: {cause}", "Fix the formula as the reported cause describes.", description = "bd rejected the rendered formula during validation. Fix the formula using the reported cause.", details { stage: "validate" };
    BEADS_WHERE_FAILED as beads_where_failed() => EXECUTION, Error,
        "active Beads registry resolution failed", "Check that bd can resolve the active registry from the working directory, then retry.", description = "The active Beads registry could not be resolved from bd. Check that bd works in this directory.", details { stage: "resolve_active_registry" };
    BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY as beads_formula_outside_active_registry(path) => EXECUTION, Error,
        "formula is outside the active Beads registry: {path}", "Set rendered_formula to the registry formula path.", description = "The rendered_formula path does not match the formula path in the active Beads registry. Set rendered_formula to the registry formula path.", details { stage: "resolve_active_registry" };
    BEADS_FORMULA_REGISTRY_AMBIGUOUS as beads_formula_registry_ambiguous(formula_name) => EXECUTION, Error,
        "active Beads registry has ambiguous formula `{formula_name}`", "Remove one of the two same-named formula files from the registry.", description = "More than one formula in the active registry has this name. Rename one so it is unique.", details { stage: "resolve_active_registry" };
    BEADS_PREVIEW_POUR_FAILED as beads_preview_pour_failed() => EXECUTION, Error,
        "Beads pour preview failed", "Correct the reported bd preview failure in the formula or environment and retry.", description = "The bd preview of a pour failed. Fix the bd failure and retry.", details { stage: "preview_pour" };
    BEADS_POUR_FAILED as beads_pour_failed() => EXECUTION, Error,
        "persistent Beads pour failed", "Inspect the bd failure and reconcile any created beads before retrying the pour.", description = "The bd pour failed. Fix the bd failure and retry.", details { stage: "pour" };
    BEADS_GRAPH_PARENT_NOT_FOUND as beads_graph_parent_not_found(parent) => EXECUTION, Error,
        "graph parent `{parent}` does not exist; create it or name an existing bead",
        "Create the parent or name an existing bead.", description = "The named graph parent does not exist. Create it or name an existing bead.";
    BEADS_GRAPH_ID_INVALID as beads_graph_id_invalid(field, value, rule) => EXECUTION, Error,
        "invalid graph {field} `{value}`; follow ADR-0023: {rule}",
        "Correct the identifier according to the named field's grammar.", description = "A graph identifier does not follow the ADR-0023 grammar for its field. Correct the identifier.", details { stage: "validate" };
    BEADS_GRAPH_SCOPE_MISMATCH as beads_graph_scope_mismatch(field, value) => EXECUTION, Error,
        "graph scope {field} disagrees with `{value}`; make compose_variables agree with the top-level parent/ref",
        "Make compose_variables agree with the top-level parent and ref.", description = "A scope value in compose_variables disagrees with the request parent or ref. Make them agree.";
    BEADS_GRAPH_FORMULA_UNSUPPORTED as beads_graph_formula_unsupported(reason) => EXECUTION, Error,
        "unsupported graph formula: {reason}; express the construct in the template or use registry pour",
        "Express the unsupported construct in the template or use registry pour.", description = "The formula uses a construct graph pour cannot express. Express it in the template or use registry pour.";
    BEADS_GRAPH_RELATION_INVALID as beads_graph_relation_invalid(index, reason) => EXECUTION, Error,
        "invalid graph relation {index}: {reason}; correct the relation",
        "Correct the relation at the reported zero-based index.", description = "A relation in the graph is not valid. Correct the relation at the reported index.";
    BEADS_GRAPH_CONFLICT as beads_graph_conflict(id, reason) => EXECUTION, Error,
        "graph bead `{id}` conflicts: {reason}; inspect its ownership or use a new ref",
        "Inspect the named bead ownership or use a new ref.", description = "A bead in the graph conflicts with an existing bead. Inspect its ownership or use a new ref.";
    BEADS_GRAPH_PLAN_CHANGED as beads_graph_plan_changed(reason, changes) shares BEADS_GRAPH_CONFLICT
        => EXECUTION, Error,
        "graph plan changed ({reason}): {changes}; run sc-compose bead repour to apply these changes",
        "The existing graph conflicts because {reason}: {changes}. Run sc-compose bead repour FORMULA --root ROOT (or sc-compose bead repour --request REQUEST for an attachment) with the original target to apply the intended revision.", description = "The existing graph differs from the new plan. Run repour to apply the revision.", details { stage: "repour" };
    BEADS_GRAPH_EDGE_CONFLICT as beads_graph_edge_conflict(from, to, existing, requested) => EXECUTION, Error,
        "graph edge {from} -> {to} has type `{existing}`, requested `{requested}`; inspect the edge or change the relation",
        "Inspect the existing edge or change the relation.", description = "A requested edge exists with a different type. Inspect the edge or change the relation.";
    BEADS_GRAPH_EDGE_MISSING as beads_graph_edge_missing(commands) => EXECUTION, Error,
        "graph edges missing; repair then retry: {commands}",
        "For each missing edge, run bd dep add <from> <to> --type <type>, then retry.", description = "Edges the graph needs are missing. Add them with bd dep add, then retry.";
    BEADS_GRAPH_READ_FAILED as beads_graph_read_failed(command, status, cause) => EXECUTION, Error,
        "graph read failed ({status}): {cause}; {command}; fix bd and retry, nothing was written",
        "Fix the bd read or preview failure and retry; no graph write was attempted.", description = "Reading the graph through bd failed, and nothing was written. Fix the bd failure and retry.";
    BEADS_GRAPH_DIRTY as beads_graph_dirty() => EXECUTION, Error,
        "database has uncommitted changes; run bd dolt commit or use --allow-uncommitted.",
        "Run bd dolt commit or use --allow-uncommitted.", description = "The Beads database has uncommitted changes. Run bd dolt commit or use --allow-uncommitted.", details { stage: "repour" };
    BEADS_GRAPH_DIRTY_UNKNOWN as beads_graph_dirty_unknown(cause) => EXECUTION, Error,
        "database cleanliness is unknown: {cause}; run bd dolt commit or use --allow-uncommitted.",
        "Run bd dolt commit or use --allow-uncommitted.", description = "Whether the Beads database has uncommitted changes could not be determined. Run bd dolt commit or use --allow-uncommitted.", details { stage: "repour" };
    BEADS_GRAPH_APPLY_PARTIAL as beads_graph_apply_partial(details, recovery) => EXECUTION, Error,
        "graph apply partially completed: {details}; reconcile and rerun repour", "{recovery}", description = "Applying the graph completed only in part. Reconcile and rerun repour.", details { stage: "repour" };
    BEADS_GRAPH_APPLY_FAILED as beads_graph_apply_failed(command, status, cause, recovery) => EXECUTION, Error,
        "graph apply failed ({status}): {cause}; {command}; {recovery}", "{recovery}", description = "Applying the graph through bd failed. Use the reported recovery and retry.";
    BEADS_GRAPH_APPLY_UNCONFIRMED as beads_graph_apply_unconfirmed(command, cause, reconcile) => EXECUTION, Error,
        "graph apply unconfirmed: {cause}; {command}; bd exited 0, so beads may have been created; {reconcile}",
        "bd exited 0, so beads may have been created. Reconcile before pouring again: run bd show on the listed ids (bd list when none are listed); a retry can create a second molecule.", description = "bd exited 0 but the apply was not confirmed, so beads may exist. Check with bd show before pouring again.";
    BEADS_RECEIPT_DESERIALIZATION_FAILED as beads_receipt_deserialization_failed(detail: "text" = "The decoder's error message.") => ADAPTER, Error,
        "{detail}", "Pass the receipt JSON exactly as this library emitted it.", description = "An adapter could not deserialize a receipt returned by this library.", details { stage: "receipt" };
    BEADS_OUTPUT_SERIALIZATION_FAILED as beads_output_serialization_failed(detail: "text" = "The encoder's error message.") => ADAPTER, Error,
        "{detail}", "Check the adapter output value and retry after correcting unsupported data.", description = "An adapter could not serialize a value it returns to its caller.", details { stage: "output" };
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
