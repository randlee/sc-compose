//! Committed documentation catalog for the linked crate.

#[path = "../../test-support/catalog_json.rs"]
pub mod catalog_json;

#[test]
fn committed_catalog_matches_the_linked_catalog() {
    catalog_json::assert_snapshot(
        &catalog_json::errors_path(env!("CARGO_MANIFEST_DIR"), "sc-composer.errors.json"),
        &catalog_json::catalog_value(&sc_composer::codes::CATALOG),
    );
}

#[test]
fn committed_snapshots_refuse_to_replace_existing_files() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("catalog.json");
    let original = "{\n  \"value\": \"original\"\n}\n";
    std::fs::write(&path, original).unwrap();
    catalog_json::assert_snapshot(&path, &serde_json::json!({"value": "original"}));
    let changed = serde_json::json!({"value": "changed"});
    assert!(std::panic::catch_unwind(|| catalog_json::assert_snapshot(&path, &changed)).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), original);
}
