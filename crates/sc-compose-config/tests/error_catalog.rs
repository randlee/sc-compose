//! Committed documentation catalog for the linked crate.

#[path = "../../test-support/catalog_json.rs"]
pub mod catalog_json;

#[test]
fn committed_catalog_matches_the_linked_catalog() {
    assert!(sc_error::empty_hints(&[sc_compose_config::codes::ALL]).is_empty());
    catalog_json::assert_snapshot(
        &catalog_json::errors_path(env!("CARGO_MANIFEST_DIR"), "sc-compose-config.errors.json"),
        &catalog_json::catalog_value(&sc_compose_config::codes::CATALOG),
    );
}
