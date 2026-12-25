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
fn every_class_is_described() {
    let catalog = &sc_composer::codes::CATALOG;
    assert_eq!(
        catalog.class_descriptions.len(),
        sc_composer::codes::CLASSES.len()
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
    for entry in sc_composer::codes::CATALOG.errors {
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
    assert!(
        checked >= 35,
        "only {checked} detail placeholders were checked"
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

#[test]
fn catalog_value_omits_undocumented_class_and_placeholder_keys() {
    mod plain {
        sc_error::error_codes! {
            classes { PLAIN }
            PLAIN_X(name) => PLAIN, Error, "x {name}", "";
        }
    }
    mod documented {
        sc_error::error_codes! {
            classes { DOC = "d" }
            DOC_X(name: "text" = "n") => DOC, Error, "x {name}", "";
        }
    }
    let plain = catalog_json::catalog_value(&plain::CATALOG);
    assert_eq!(plain["classes"], serde_json::json!([{"name": "PLAIN"}]));
    assert_eq!(
        plain["errors"][0]["placeholders"],
        serde_json::json!([{"name": "name"}])
    );
    let documented = catalog_json::catalog_value(&documented::CATALOG);
    assert_eq!(
        documented["classes"],
        serde_json::json!([{"name": "DOC", "description": "d"}])
    );
    assert_eq!(
        documented["errors"][0]["placeholders"],
        serde_json::json!([{"name": "name", "type": "text", "description": "n"}])
    );
    assert_eq!(plain::plain_x("a").to_string(), "x a");
    assert_eq!(documented::doc_x("a").to_string(), "x a");
}

mod demo {
    sc_error::error_codes! {
        classes { INPUT = "Inputs a caller supplied." }
        DEMO_INPUT_INVALID(name: "text" = "The input name.") => INPUT, Error,
            "invalid input {name}", "inspect {name}", description = "The named input could not be used.";
        DEMO_INPUT_MISSING(name: "text" = "The input name.") shares DEMO_INPUT_INVALID => INPUT, Error,
            "missing input {name}", "inspect {name}", description = "The named input could not be used.";
        DEMO_RATE_LOW(rate: f64, slot: usize = "Slot that was measured.") wire "DEMO.RATE_LOW" => INPUT, Warning,
            "rate {rate} at slot {slot}", "raise the rate";
    }
}

/// Only the crate name, its version and the module path depend on this test's location.
#[test]
fn the_sample_catalog_is_what_its_rows_produce() {
    let mut actual = catalog_json::catalog_value(&demo::CATALOG);
    actual["crate"] = "demo".into();
    actual["version"] = "0.1.0".into();
    for entry in actual["errors"].as_array_mut().unwrap() {
        entry["crate"] = "demo".into();
        assert_eq!(entry["module"], "error_catalog::demo");
        entry["module"] = "demo::codes".into();
    }
    let sample: serde_json::Value = serde_json::from_str(include_str!(
        "../../sc-error/tests/fixtures/catalog.sample.json"
    ))
    .unwrap();
    assert_eq!(actual, sample);
}

#[test]
fn a_dotted_code_and_typed_values_read_back_from_the_document() {
    let error = demo::demo_rate_low(59.94, 3);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["code"], "DEMO.RATE_LOW");
    assert_eq!(
        document["details"],
        serde_json::json!({"rate": 59.94, "slot": 3})
    );
    let read = document["code"].as_str().unwrap();
    let declared = demo::ALL.iter().find(|code| code.wire() == read);
    assert_eq!(declared, Some(&demo::DEMO_RATE_LOW));
}

/// The Python schema test validates this file, so it must be a real document.
#[test]
fn the_sample_document_is_what_the_library_writes() {
    let error = demo::demo_rate_low(59.94, 3).with_source(sc_error::Error::usage("no input"));
    let actual: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    let sample: serde_json::Value = serde_json::from_str(include_str!(
        "../../sc-error/tests/fixtures/document.sample.json"
    ))
    .unwrap();
    assert_eq!(actual, sample);
}

/// A code chosen at run time leaves out a hint that needs values; the schema test validates this file.
#[test]
fn the_sample_document_without_a_hint_is_what_the_library_writes() {
    let error = sc_error::Error::from_code(sc_error::standard::ERR_ARGUMENT, "made at run time");
    let actual: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    let sample: serde_json::Value = serde_json::from_str(include_str!(
        "../../sc-error/tests/fixtures/document.no-hint.sample.json"
    ))
    .unwrap();
    assert_eq!(actual, sample);
}
