//! Fixed differential probes for the shared YAML decoder.

use sc_composer::{
    ExtractFormat, ExtractRequest, VariableName, codes, extract, parse_template_document,
    parse_var_file_contents,
};
use serde_json::{Value, json};

fn fixture_case(path: &str) -> Value {
    include_str!("fixtures/yaml-compat/serde-yaml-0.9.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("valid frozen fixture"))
        .find(|case| case["path"] == path)
        .unwrap_or_else(|| panic!("missing frozen YAML case {path}"))
}

#[test]
fn shared_decoder_matches_frozen_serde_yaml_corpus_case() {
    let case =
        fixture_case("crates/sc-composer/tests/fixtures/reverse-extract/yaml-atm-config.yaml");
    let input = case["input"].as_str().unwrap();
    let expected = case["expected"]["value"].clone();

    let retired = serde_yaml::from_str::<serde_yaml::Value>(input).unwrap();
    let retired = serde_json::to_value(retired).unwrap();
    assert_eq!(retired, expected, "frozen serde_yaml oracle drifted");
    assert_eq!(
        serde_json::to_value(parse_var_file_contents(input).unwrap()).unwrap(),
        expected
    );
}

#[test]
fn shared_decoder_preserves_json_compatible_yaml_scalar_kinds() {
    let input = "quoted: '012'\nboolean: true\nnothing: ~\ninteger: 0x1f\n";
    let expected = json!({
        "quoted": "012",
        "boolean": true,
        "nothing": null,
        "integer": 31
    });

    let retired = serde_yaml::from_str::<serde_yaml::Value>(input).unwrap();
    assert_eq!(serde_json::to_value(retired).unwrap(), expected);
    assert_eq!(
        serde_json::to_value(parse_var_file_contents(input).unwrap()).unwrap(),
        expected
    );
}

#[test]
fn frontmatter_keeps_typed_names_and_maps_nonfinite_metadata_to_null() {
    let parsed = parse_template_document(
        "---\nrequired_variables: [123]\nmetadata: {enabled: true, amount: .inf}\n---\nbody",
    )
    .unwrap();
    let frontmatter = parsed.frontmatter().unwrap();

    assert_eq!(
        frontmatter.required_variables(),
        &[VariableName::new("123").unwrap()]
    );
    assert_eq!(
        serde_json::to_value(frontmatter.metadata()).unwrap(),
        json!({"enabled": true, "amount": null})
    );
}

#[test]
fn frontmatter_nonfinite_default_keeps_the_v190_shape_error() {
    let error = parse_template_document("---\ndefaults: {amount: .inf}\n---\nbody").unwrap_err();

    assert_eq!(error.code(), codes::ERR_VAL_OBJECT_SHAPE);
    assert_eq!(
        error.message(),
        "expected a JSON-compatible number at line 1, column 20"
    );
}

#[test]
fn yaml_extraction_keeps_structural_capture_and_numeric_equivalence() {
    let report = extract(&ExtractRequest::new(
        "record: {name: '{{ person }}', count: 1}",
        "record: {name: Ada, count: 1.0}",
        ExtractFormat::Yaml,
        &[],
        &[],
    ))
    .unwrap();

    assert_eq!(report.values[&VariableName::new("person").unwrap()], "Ada");
}

#[test]
fn strict_json_duplicate_input_remains_a_configuration_parse_error() {
    let error = parse_var_file_contents("{\"value\": 1, \"value\": 2}").unwrap_err();

    assert_eq!(error.code(), codes::ERR_CONFIG_PARSE);
}
