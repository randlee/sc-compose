//! Committed documentation catalog for the linked crate.

#[path = "../../test-support/catalog_json.rs"]
pub mod catalog_json;

#[test]
fn committed_catalog_matches_the_linked_catalog() {
    assert!(sc_error::empty_hints(&[sc_composer::codes::ALL]).is_empty());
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

#[test]
fn sc_error_catalog_matches_the_committed_file() {
    catalog_json::assert_snapshot(
        &catalog_json::errors_path(env!("CARGO_MANIFEST_DIR"), "sc-error.errors.json"),
        &catalog_json::catalog_value(&sc_error::standard::CATALOG),
    );
}

#[test]
fn sc_error_schema_required_keys_match_the_document() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../sc-error/schema/error-1.json")).unwrap();
    let error = sc_error::Error::argument("format", "json", "xml");
    let text = error.to_json();
    let document: serde_json::Value = serde_json::from_str(&text).unwrap();
    let required = schema["required"].as_array().unwrap();
    assert_eq!(required.len(), document.as_object().unwrap().len());
    let mut previous = 0;
    for key in required {
        let key = key.as_str().unwrap();
        assert!(document.get(key).is_some(), "{key}");
        let offset = text.find(&format!("\"{key}\":")).unwrap();
        assert!(offset >= previous, "key order: {key}");
        previous = offset;
    }
}

#[test]
fn config_parse_from_a_file_carries_a_path() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("variables.yaml");
    std::fs::write(&path, "name: [\n").unwrap();
    let error = sc_composer::load_var_file(&path).unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_CONFIG_PARSE);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["path"], path.to_string_lossy().as_ref());
}
