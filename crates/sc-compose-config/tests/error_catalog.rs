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

#[test]
fn every_class_is_described() {
    let catalog = &sc_compose_config::codes::CATALOG;
    assert_eq!(
        catalog.class_descriptions.len(),
        sc_compose_config::codes::CLASSES.len()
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
    for entry in sc_compose_config::codes::CATALOG.errors {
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
    assert_eq!(checked, 6);
}
