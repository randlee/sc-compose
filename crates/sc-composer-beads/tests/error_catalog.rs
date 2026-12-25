//! Committed documentation catalog for the linked crate.

#[path = "../../test-support/catalog_json.rs"]
pub mod catalog_json;

#[test]
fn committed_catalog_matches_the_linked_catalog() {
    catalog_json::assert_snapshot(
        &catalog_json::errors_path(env!("CARGO_MANIFEST_DIR"), "sc-composer-beads.errors.json"),
        &catalog_json::catalog_value(&sc_composer_beads::codes::CATALOG),
    );
}

#[test]
fn beads_codes_all_have_actionable_hints() {
    assert!(sc_error::empty_hints(&[sc_composer_beads::codes::ALL]).is_empty());
}

#[test]
fn every_code_has_a_static_or_boundary_stage() {
    use sc_composer_beads::codes::*;
    let boundary = [
        BEADS_DIRECT_STAGING_FAILED,
        BEADS_DIRECT_SOURCE_FAILED,
        BEADS_DIRECT_SNAPSHOT_FAILED,
        BEADS_RELATION_RULE_INVALID,
        BEADS_FORMULA_NOT_FILE,
        BEADS_FORMULA_EXTENSION_UNSUPPORTED,
        BEADS_TEMPLATE_PATH_INVALID,
        BEADS_OUTPUT_PATH_INVALID,
        BEADS_TEMPLATE_OUTSIDE_WORKING_DIR,
        BEADS_OUTPUT_OUTSIDE_WORKING_DIR,
        BEADS_OUTPUT_PATH_SYMLINK,
        BEADS_PATH_NOT_UTF8,
        BEADS_VARIABLE_VALUE_INVALID,
        BEADS_PROCESS_OUTPUT_LIMIT,
        BEADS_GRAPH_PARENT_NOT_FOUND,
        BEADS_GRAPH_SCOPE_MISMATCH,
        BEADS_GRAPH_FORMULA_UNSUPPORTED,
        BEADS_GRAPH_RELATION_INVALID,
        BEADS_GRAPH_CONFLICT,
        BEADS_GRAPH_EDGE_CONFLICT,
        BEADS_GRAPH_EDGE_MISSING,
        BEADS_GRAPH_READ_FAILED,
        BEADS_GRAPH_APPLY_FAILED,
        BEADS_GRAPH_APPLY_UNCONFIRMED,
    ];
    for code in ALL {
        let stage = code
            .details()
            .iter()
            .find_map(|(key, value)| (*key == "stage").then_some(*value));
        let at_boundary = boundary.iter().any(|row| row.same_row(*code));
        assert_ne!(stage.is_some(), at_boundary, "{}", code.wire());
        if let Some(stage) = stage {
            assert!(
                sc_composer_beads::BeadStage::ALL
                    .iter()
                    .any(|candidate| candidate.as_str() == stage),
                "{}: {stage}",
                code.wire()
            );
        }
    }
    assert_eq!(boundary.len(), 24);
}

#[test]
fn every_class_is_described() {
    let catalog = &sc_composer_beads::codes::CATALOG;
    assert_eq!(
        catalog.class_descriptions.len(),
        sc_composer_beads::codes::CLASSES.len()
    );
    assert!(
        catalog
            .class_descriptions
            .iter()
            .all(|text| !text.is_empty())
    );
}

#[test]
fn every_detail_placeholder_is_documented() {
    let mut checked = 0;
    for entry in sc_composer_beads::codes::CATALOG.errors {
        if !entry.code.params().contains(&"detail") {
            continue;
        }
        let detail = entry
            .placeholders
            .iter()
            .find(|item| item.name == "detail")
            .unwrap();
        assert_eq!(detail.kind, "text", "{}", entry.code.wire());
        assert!(!detail.description.is_empty(), "{}", entry.code.wire());
        checked += 1;
    }
    assert_eq!(checked, 3);
}
