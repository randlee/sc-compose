//! The `BEADS_*` table keeps the v1.9.0 contract and agrees with the
//! error-code registry document.
#![cfg(test)]

use super::{BeadCode, BeadComposeError, BeadErrorClass};

/// Rows added after v1.9.0 (phase z, unreleased).
const NEW_SINCE_V190: &[&str] = &["BEADS_BD_CAPTURE_FAILED", "BEADS_RELATION_RULE_INVALID"];

/// Values at `v1.9.0`, taken from `BeadComposeError::{code,class,stage}` and
/// the CLI's `bead_error_exit_code`: (code, class, stage, CLI exit status).
/// `BEADS_PROCESS_OUTPUT_LIMIT` takes its stage from the error.
const V190: &[(&str, &str, Option<&str>, i32)] = &[
    ("BEADS_REQUEST_READ_FAILED", "request", None, 3),
    ("BEADS_DIRECT_REQUEST_INVALID", "request", None, 3),
    ("BEADS_DIRECT_STAGING_FAILED", "execution", None, 2),
    ("BEADS_DIRECT_SOURCE_FAILED", "execution", None, 2),
    ("BEADS_DIRECT_SNAPSHOT_FAILED", "execution", None, 2),
    ("BEADS_REQUEST_DESERIALIZATION_FAILED", "request", None, 3),
    ("BEADS_RELATION_ENDPOINT_INVALID", "request", None, 3),
    ("BEADS_UNKNOWN_SCHEMA", "request", None, 3),
    ("BEADS_FORMULA_NOT_FILE", "request", None, 3),
    ("BEADS_FORMULA_EXTENSION_UNSUPPORTED", "request", None, 3),
    ("BEADS_TEMPLATE_PATH_INVALID", "request", None, 3),
    ("BEADS_OUTPUT_PATH_INVALID", "request", None, 3),
    ("BEADS_OUTPUT_PATH_INVALID", "execution", Some("repour"), 2),
    ("BEADS_TEMPLATE_OUTSIDE_WORKING_DIR", "request", None, 3),
    ("BEADS_OUTPUT_OUTSIDE_WORKING_DIR", "request", None, 3),
    ("BEADS_OUTPUT_PATH_SYMLINK", "request", None, 3),
    ("BEADS_PATH_NOT_UTF8", "request", None, 3),
    ("BEADS_VARIABLE_KEY_INVALID", "request", None, 3),
    ("BEADS_VARIABLE_KEY_DUPLICATE", "request", None, 3),
    ("BEADS_VARIABLE_VALUE_INVALID", "request", None, 3),
    ("BEADS_FORMULA_NAME_REQUIRED", "request", None, 3),
    ("BEADS_POUR_AUTH_REQUIRED", "request", None, 3),
    ("BEADS_POUR_AUTH_INVALID", "request", None, 3),
    ("BEADS_BD_UNAVAILABLE", "execution", Some("validate"), 2),
    (
        "BEADS_PROCESS_ARGUMENT_INVALID",
        "execution",
        Some("validate"),
        2,
    ),
    ("BEADS_PROCESS_OUTPUT_LIMIT", "execution", None, 2),
    ("BEADS_RENDER_FAILED", "execution", Some("render"), 2),
    ("BEADS_COOK_FAILED", "execution", Some("validate"), 2),
    (
        "BEADS_WHERE_FAILED",
        "execution",
        Some("resolve_active_registry"),
        2,
    ),
    (
        "BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY",
        "execution",
        Some("resolve_active_registry"),
        2,
    ),
    (
        "BEADS_FORMULA_REGISTRY_AMBIGUOUS",
        "execution",
        Some("resolve_active_registry"),
        2,
    ),
    (
        "BEADS_PREVIEW_POUR_FAILED",
        "execution",
        Some("preview_pour"),
        2,
    ),
    ("BEADS_POUR_FAILED", "execution", Some("pour"), 2),
    ("BEADS_GRAPH_PARENT_NOT_FOUND", "execution", None, 2),
    ("BEADS_GRAPH_ID_INVALID", "execution", Some("validate"), 2),
    ("BEADS_GRAPH_SCOPE_MISMATCH", "execution", None, 2),
    ("BEADS_GRAPH_FORMULA_UNSUPPORTED", "execution", None, 2),
    ("BEADS_GRAPH_RELATION_INVALID", "execution", None, 2),
    ("BEADS_GRAPH_CONFLICT", "execution", None, 2),
    ("BEADS_GRAPH_CONFLICT", "execution", Some("repour"), 2),
    ("BEADS_GRAPH_EDGE_CONFLICT", "execution", None, 2),
    ("BEADS_GRAPH_EDGE_MISSING", "execution", None, 2),
    ("BEADS_GRAPH_READ_FAILED", "execution", None, 2),
    ("BEADS_GRAPH_DIRTY", "execution", Some("repour"), 2),
    ("BEADS_GRAPH_DIRTY_UNKNOWN", "execution", Some("repour"), 2),
    ("BEADS_GRAPH_APPLY_PARTIAL", "execution", Some("repour"), 2),
    ("BEADS_GRAPH_APPLY_FAILED", "execution", None, 2),
    ("BEADS_GRAPH_APPLY_UNCONFIRMED", "execution", None, 2),
];

fn class_name(class: BeadErrorClass) -> &'static str {
    match class {
        BeadErrorClass::Request => "request",
        BeadErrorClass::Execution => "execution",
    }
}

#[test]
fn every_beads_code_keeps_its_v1_9_0_class_stage_and_exit_status() {
    let actual: Vec<_> = BeadCode::ALL
        .iter()
        .filter(|row| !NEW_SINCE_V190.contains(&row.code))
        .map(|row| {
            (
                row.code,
                class_name(row.class),
                row.stage.map(crate::BeadStage::as_str),
                // The CLI's bead_error_exit_code at v1.9.0 and now.
                if row.class == BeadErrorClass::Request {
                    3
                } else {
                    2
                },
            )
        })
        .collect();
    assert_eq!(actual, V190);
    assert_eq!(
        BeadComposeError::RECEIPT_DESERIALIZATION_FAILED_CODE,
        "BEADS_RECEIPT_DESERIALIZATION_FAILED"
    );
    assert_eq!(
        BeadComposeError::OUTPUT_SERIALIZATION_FAILED_CODE,
        "BEADS_OUTPUT_SERIALIZATION_FAILED"
    );
}

#[test]
fn registry_document_lists_every_code_with_its_table_class() {
    let doc = include_str!("../../../../docs/error-code-registry.md");
    let mut documented: Vec<(&str, &str)> = doc
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('|').map(str::trim).skip(1);
            let code = cells.next()?.strip_prefix('`')?.strip_suffix('`')?;
            let class = cells.next()?;
            (code.starts_with("BEADS_") && class != "retired").then_some((code, class))
        })
        .collect();
    let mut table: Vec<(&str, &str)> = BeadCode::ALL
        .iter()
        .map(|row| (row.code, class_name(row.class)))
        .chain([
            (
                BeadComposeError::RECEIPT_DESERIALIZATION_FAILED_CODE,
                "adapter",
            ),
            (
                BeadComposeError::OUTPUT_SERIALIZATION_FAILED_CODE,
                "adapter",
            ),
        ])
        .collect();
    // A code shared by two rows is documented once, by its primary class.
    table.retain(|row| row != &(BeadComposeError::OUTPUT_PATH_INVALID_CODE, "execution"));
    documented.sort_unstable();
    table.sort_unstable();
    table.dedup();
    assert_eq!(documented, table);
}
