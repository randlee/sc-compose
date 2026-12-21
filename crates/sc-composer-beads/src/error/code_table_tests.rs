//! The `BEADS_*` table keeps the v1.9.0 contract and agrees with the
//! error-code registry document.
#![cfg(test)]

use super::row_stage;
use crate::codes;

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

#[test]
fn every_beads_code_keeps_its_v1_9_0_class_stage_and_exit_status() {
    let actual: Vec<_> = codes::ALL
        .iter()
        .filter(|row| !NEW_SINCE_V190.contains(&row.wire()) && row.class() != codes::ADAPTER)
        .map(|row| {
            (
                row.wire(),
                row.class().name().to_lowercase(),
                row_stage(*row).map(crate::BeadStage::as_str),
                // The CLI's bead_error_exit_code at v1.9.0 and now.
                if row.class() == codes::REQUEST { 3 } else { 2 },
            )
        })
        .collect();
    let expected: Vec<_> = V190
        .iter()
        .map(|(code, class, stage, exit)| {
            let stage = if matches!(
                *code,
                "BEADS_REQUEST_READ_FAILED"
                    | "BEADS_DIRECT_REQUEST_INVALID"
                    | "BEADS_REQUEST_DESERIALIZATION_FAILED"
                    | "BEADS_RELATION_ENDPOINT_INVALID"
                    | "BEADS_UNKNOWN_SCHEMA"
                    | "BEADS_VARIABLE_KEY_INVALID"
                    | "BEADS_VARIABLE_KEY_DUPLICATE"
                    | "BEADS_FORMULA_NAME_REQUIRED"
                    | "BEADS_POUR_AUTH_REQUIRED"
                    | "BEADS_POUR_AUTH_INVALID"
            ) {
                Some("request")
            } else {
                *stage
            };
            (*code, (*class).to_owned(), stage, *exit)
        })
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(
        codes::BEADS_RECEIPT_DESERIALIZATION_FAILED.wire(),
        "BEADS_RECEIPT_DESERIALIZATION_FAILED"
    );
    assert_eq!(
        codes::BEADS_OUTPUT_SERIALIZATION_FAILED.wire(),
        "BEADS_OUTPUT_SERIALIZATION_FAILED"
    );
}

#[test]
fn table_has_no_stray_duplicate_wires_and_every_class_is_used() {
    assert!(sc_error::duplicate_wires(&[codes::ALL]).is_empty());
    for class in codes::CLASSES {
        assert!(codes::ALL.iter().any(|row| row.class() == *class));
    }
}

#[test]
fn registry_document_lists_every_code_with_its_table_class() {
    let doc = include_str!("../../../../docs/error-code-registry.md");
    let mut documented: Vec<(&str, String)> = doc
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('|').map(str::trim).skip(1);
            let code = cells.next()?.strip_prefix('`')?.strip_suffix('`')?;
            let class = cells.next()?;
            (code.starts_with("BEADS_") && class != "retired").then(|| (code, class.to_owned()))
        })
        .collect();
    // A code shared by two rows is documented once, by its primary row.
    let mut table: Vec<(&str, String)> = Vec::new();
    for row in codes::ALL {
        if table.iter().all(|(wire, _)| *wire != row.wire()) {
            table.push((row.wire(), row.class().name().to_lowercase()));
        }
    }
    documented.sort_unstable();
    table.sort_unstable();
    assert_eq!(documented, table);
}
