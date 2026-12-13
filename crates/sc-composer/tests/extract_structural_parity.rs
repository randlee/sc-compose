use sc_composer::{ExtractFormat, ExtractRequest, VariableName, extract};
use serde_json::json;
use std::error::Error as _;

fn compare_cases(format: ExtractFormat, cases: &[(&str, &str, &str, bool)]) {
    for (label, template, rendered, succeeds) in cases {
        let result = extract(&ExtractRequest::new(template, rendered, format, &[], &[]));
        assert_eq!(result.is_ok(), *succeeds, "{format:?}/{label}: {result:?}");
        let wire = match result {
            Ok(report) => {
                if *label == "capture" {
                    assert_eq!(report.values.get(&VariableName::new("name").unwrap()).map(String::as_str), Some("Ada"));
                    assert_eq!(report.occurrences.len(), 1);
                }
                if *label == "empty" {
                    assert_eq!(report.confidence.to_bits(), (if format == ExtractFormat::Json { 0.0_f64 } else { 1.0_f64 }).to_bits());
                }
                serde_json::to_string(&report).unwrap()
            }
            Err(error) => serde_json::to_string(&json!({
                "code": error.code(), "message": error.to_string(),
                "diagnostic": error.diagnostic(), "recovery": format!("{:?}", error.recovery_hints()),
                "source": error.source().map(ToString::to_string),
            })).unwrap(),
        };
        println!("EXTRACT_PARITY|{format:?}/{label}|{wire}");
    }
}

#[test]
fn json_structural_contract() {
    compare_cases(
        ExtractFormat::Json,
        &[
            (
                "capture",
                r#"{"λ.field":[{"v":"{{ name }}"}]}"#,
                r#"{"λ.field":[{"v":"Ada"}]}"#,
                true,
            ),
            ("empty", "{}", "{}", true),
            (
                "scalar",
                r#"{"v":true,"n":null}"#,
                r#"{"v":true,"n":null}"#,
                true,
            ),
            ("null", r#"{"v":null}"#, r#"{"v":false}"#, false),
            ("number-kind", r#"{"v":1}"#, r#"{"v":1.0}"#, false),
            ("string-type", r#"{"v":"{{ name }}"}"#, r#"{"v":2}"#, false),
            ("array-length", r#"{"v":[1]}"#, r#"{"v":[]}"#, false),
            ("extra-key", r#"{"v":1}"#, r#"{"v":1,"extra":2}"#, false),
            (
                "error-order",
                r#"{"b":1,"a":2}"#,
                r#"{"b":0,"a":0,"extra":0}"#,
                false,
            ),
            ("dynamic-key", r#"{"{{ name }}":"x"}"#, "{}", false),
            (
                "adjacent",
                r#"{"v":"{{ a }}{{ b }}"}"#,
                r#"{"v":"ab"}"#,
                false,
            ),
            ("statements", r#"{"v":"{% if x %}"}"#, "{", false),
            ("malformed", "{}", "{", false),
            ("duplicate", "{}", r#"{"a":1,"a":2}"#, false),
        ],
    );
}

#[test]
fn toml_structural_contract() {
    compare_cases(
        ExtractFormat::Toml,
        &[
            (
                "capture",
                "[\"λ.field\"]\nv=[\"{{ name }}\"]",
                "[\"λ.field\"]\nv=[\"Ada\"]",
                true,
            ),
            (
                "scalar",
                "v=true\nn=2020-01-01",
                "v=true\nn=2020-01-01",
                true,
            ),
            ("nan", "v=nan", "v=nan", false),
            ("negative-zero", "v=0.0", "v=-0.0", true),
            ("string-type", "v=\"{{ name }}\"", "v=2", false),
            ("array-length", "v=[1]", "v=[]", false),
            ("table-array-length", "[[v]]\nx=1", "v=[]", false),
            ("extra-key", "v=1", "v=1\nextra=2", false),
            ("error-order", "b=1\na=2", "b=0\na=0\nextra=0", false),
            ("dynamic-key", "\"{{ name }}\"=\"x\"", "v=1", false),
            ("adjacent", "v=\"{{ a }}{{ b }}\"", "v=\"ab\"", false),
            ("statements", "v=\"{% if x %}\"", "v=[", false),
            ("malformed", "v=1", "v=[", false),
            ("duplicate", "v=1", "a=1\na=2", false),
        ],
    );
}

#[test]
fn yaml_structural_contract() {
    compare_cases(
        ExtractFormat::Yaml,
        &[
            (
                "capture",
                "λ.field: [{v: '{{ name }}'}]",
                "λ.field: [{v: Ada}]",
                true,
            ),
            ("empty", "{}", "{}", true),
            ("scalar", "v: true\nn: null", "v: true\nn: null", true),
            ("nan", "v: .nan", "v: .nan", true),
            ("numeric-spelling", "v: 1", "v: 1.0", true),
            ("null", "v: null", "v: false", false),
            ("string-type", "v: '{{ name }}'", "v: 2", false),
            ("string-map", "v: '{{ name }}'", "v: {}", false),
            ("sequence-length", "v: [1]", "v: []", false),
            ("extra-key", "v: 1", "v: 1\nextra: 2", false),
            ("error-order", "b: 1\na: 2", "b: 0\na: 0\nextra: 0", false),
            ("dynamic-key", "'{{ name }}': x", "v: 1", false),
            ("adjacent", "v: '{{ a }}{{ b }}'", "v: ab", false),
            ("statements", "v: '{% if x %}'", "[", false),
            ("malformed", "v: 1", "[", false),
            ("duplicate", "v: 1", "a: 1\na: 2", false),
        ],
    );
}
