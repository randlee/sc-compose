use std::fmt::Write as _;

use sc_composer::{ExtractFormat, ExtractRequest, ExtractionDiagnosticKind, VariableName, extract};

fn compare_cases(format: ExtractFormat, cases: &[(&str, &str, &str, bool)]) {
    let (shape, malformed, duplicate, value) = match format {
        ExtractFormat::Json => (
            sc_composer::codes::ERR_EXTRACT_JSON_SHAPE_MISMATCH,
            sc_composer::codes::ERR_EXTRACT_JSON_MALFORMED,
            sc_composer::codes::ERR_EXTRACT_JSON_DUPLICATE_KEY,
            sc_composer::codes::ERR_EXTRACT_JSON_VALUE_UNSUPPORTED,
        ),
        ExtractFormat::Toml => (
            sc_composer::codes::ERR_EXTRACT_TOML_SHAPE_MISMATCH,
            sc_composer::codes::ERR_EXTRACT_TOML_MALFORMED,
            sc_composer::codes::ERR_EXTRACT_TOML_DUPLICATE_KEY,
            sc_composer::codes::ERR_EXTRACT_TOML_VALUE_UNSUPPORTED,
        ),
        ExtractFormat::Yaml => (
            sc_composer::codes::ERR_EXTRACT_YAML_SHAPE_MISMATCH,
            sc_composer::codes::ERR_EXTRACT_YAML_MALFORMED,
            sc_composer::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY,
            sc_composer::codes::ERR_EXTRACT_YAML_VALUE_UNSUPPORTED,
        ),
        _ => unreachable!(),
    };
    for (label, template, rendered, succeeds) in cases {
        let result = extract(&ExtractRequest::new(template, rendered, format, &[], &[]));
        assert_eq!(result.is_ok(), *succeeds, "{format:?}/{label}: {result:?}");
        match result {
            Ok(report) => {
                if *label == "capture" {
                    assert_eq!(
                        report
                            .values
                            .get(&VariableName::new("name").unwrap())
                            .map(String::as_str),
                        Some("Ada")
                    );
                    assert_eq!(report.occurrences.len(), 1);
                }
            }
            Err(error) => {
                let code = match *label {
                    "duplicate" => duplicate,
                    "malformed" => malformed,
                    "adjacent" => sc_composer::codes::ERR_EXTRACT_AMBIGUOUS,
                    "dynamic-key" => value,
                    "statements" => sc_composer::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
                    _ => shape,
                };
                let kind = match *label {
                    "duplicate" | "malformed" => ExtractionDiagnosticKind::Malformed,
                    "adjacent" => ExtractionDiagnosticKind::Ambiguous,
                    _ => ExtractionDiagnosticKind::Unsupported,
                };
                assert_eq!(error.code(), code, "{format:?}/{label}");
                assert_eq!(
                    error
                        .detail::<sc_composer::ExtractionDiagnostic>()
                        .unwrap()
                        .kind,
                    kind,
                    "{format:?}/{label}"
                );
            }
        }
    }
}

#[test]
fn formats_use_confidence_from_available_evidence() {
    for (format, source, expected) in [
        (ExtractFormat::Json, "{}", 0.0_f64),
        (ExtractFormat::Yaml, "{}", 0.0_f64),
        (ExtractFormat::Toml, "# empty document\n", 0.0_f64),
        (ExtractFormat::Raw, "literal", 1.0_f64),
    ] {
        let report = extract(&ExtractRequest::new(source, source, format, &[], &[])).unwrap();
        assert_eq!(
            report.confidence.to_bits(),
            expected.to_bits(),
            "{format:?}"
        );
    }

    let xml = extract(&ExtractRequest::new(
        "<root/>",
        "<root/>",
        ExtractFormat::Xml,
        &[],
        &[],
    ))
    .unwrap();
    assert_eq!(xml.confidence.to_bits(), 1.0_f64.to_bits());
}

#[test]
fn equivalent_nonzero_evidence_has_matching_confidence_across_formats() {
    let cases = [
        (
            ExtractFormat::Json,
            r#"{"name":"Name: {{ name }}!"}"#,
            r#"{"name":"Name: Ada!"}"#,
        ),
        (
            ExtractFormat::Yaml,
            "name: \"Name: {{ name }}!\"",
            "name: \"Name: Ada!\"",
        ),
        (
            ExtractFormat::Toml,
            "name = \"Name: {{ name }}!\"",
            "name = \"Name: Ada!\"",
        ),
        (ExtractFormat::Raw, "Name: {{ name }}!", "Name: Ada!"),
        (
            ExtractFormat::Xml,
            "<root>Name: {{ name }}!</root>",
            "<root>Name: Ada!</root>",
        ),
    ];

    let mut confidences = Vec::new();
    for (format, template, rendered) in cases {
        let report = extract(&ExtractRequest::new(template, rendered, format, &[], &[]))
            .expect("equivalent evidence should extract");
        assert_eq!(report.values[&VariableName::new("name").unwrap()], "Ada");
        confidences.push((format, report.confidence));
    }

    let expected = confidences[0].1;
    assert_eq!(expected.to_bits(), 1.0_f64.to_bits());
    for (format, confidence) in confidences {
        assert_eq!(confidence.to_bits(), expected.to_bits(), "{format:?}");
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
            ("empty", "# empty document\n", "# empty document\n", true),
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

#[test]
fn toml_duplicates_are_rejected_before_a_deserialization_seed_runs() {
    use serde::de::{DeserializeSeed, IgnoredAny};
    use std::cell::Cell;
    struct Probe<'a>(&'a Cell<bool>);
    impl<'de> DeserializeSeed<'de> for Probe<'_> {
        type Value = IgnoredAny;
        fn deserialize<D: serde::Deserializer<'de>>(
            self,
            deserializer: D,
        ) -> Result<Self::Value, D::Error> {
            self.0.set(true);
            serde::Deserialize::deserialize(deserializer)
        }
    }
    let entered = Cell::new(false);
    let result = toml::de::Deserializer::parse("a=1\na=2")
        .and_then(|deserializer| Probe(&entered).deserialize(deserializer));
    result.expect_err("native TOML parser must reject the duplicate before the seed");
    assert!(!entered.get());
}

#[test]
fn toml_depth_guards_cover_arrays_and_dotted_tables() {
    let array = format!("v={}1{}", "[".repeat(130), "]".repeat(130));
    let dotted = format!(
        "{}.v=1",
        (0..66)
            .map(|index| format!("level{index}"))
            .collect::<Vec<_>>()
            .join(".")
    );
    for rendered in [array, dotted] {
        let error = extract(&ExtractRequest::new(
            "v=\"{{ name }}\"",
            &rendered,
            ExtractFormat::Toml,
            &[],
            &[],
        ))
        .expect_err("deep TOML input");
        assert_eq!(error.code(), sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT);
        assert_eq!(
            error
                .detail::<sc_composer::ExtractionDiagnostic>()
                .unwrap()
                .kind,
            ExtractionDiagnosticKind::Malformed
        );
    }
}

#[test]
fn xml_parser_enforces_removed_duplicate_and_end_name_guards() {
    use std::error::Error as _;
    for rendered in ["<root a=\"1\" a=\"2\"/>", "<root><child></root>"] {
        let error = extract(&ExtractRequest::new(
            "<root/>",
            rendered,
            ExtractFormat::Xml,
            &[],
            &[],
        ))
        .expect_err("malformed XML");
        assert_eq!(error.code(), sc_composer::codes::ERR_EXTRACT_MALFORMED);
        assert_eq!(
            error
                .detail::<sc_composer::ExtractionDiagnostic>()
                .unwrap()
                .kind,
            ExtractionDiagnosticKind::Malformed
        );
        assert!(error.source().is_some());
    }
}

fn block_yaml(containers: usize, empty: bool) -> String {
    let mut source = String::new();
    for level in 0..containers - usize::from(empty) {
        let suffix = if !empty && level == containers - 1 {
            " leaf"
        } else {
            ""
        };
        writeln!(source, "{}level{level}:{suffix}", "  ".repeat(level)).unwrap();
    }
    if empty {
        writeln!(source, "{}{{}}", "  ".repeat(containers - 1)).unwrap();
    }
    source
}

#[test]
fn sixty_four_and_sixty_five_container_boundaries_use_input_limit() {
    for containers in [64, 65] {
        for empty in [false, true] {
            let leaf = if empty { "" } else { "\"leaf\"" };
            let flow = format!(
                "{}{}{}",
                "[".repeat(containers),
                leaf,
                "]".repeat(containers)
            );
            for format in [ExtractFormat::Json, ExtractFormat::Yaml] {
                let result = extract(&ExtractRequest::new(&flow, &flow, format, &[], &[]));
                if containers == 64 || (empty && matches!(format, ExtractFormat::Yaml)) {
                    result.expect("accepted flow containers");
                } else {
                    assert_eq!(
                        result.expect_err("65 flow containers").code(),
                        sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT
                    );
                }
            }
            let block = block_yaml(containers, empty);
            let result = extract(&ExtractRequest::new(
                &block,
                &block,
                ExtractFormat::Yaml,
                &[],
                &[],
            ));
            if containers == 64 || empty {
                result.expect("accepted block-YAML boundary");
            } else {
                assert_eq!(
                    result
                        .expect_err("65 block containers and scalar leaf")
                        .code(),
                    sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT
                );
            }
        }
    }
    let mixed = format!("value: {}{}", "[".repeat(64), "]".repeat(64));
    extract(&ExtractRequest::new(
        &mixed,
        &mixed,
        ExtractFormat::Yaml,
        &[],
        &[],
    ))
    .expect("block root with 64 empty flow containers");
    let too_open = format!("{}{}", "[".repeat(66), "]".repeat(66));
    assert_eq!(
        extract(&ExtractRequest::new(
            &too_open,
            &too_open,
            ExtractFormat::Yaml,
            &[],
            &[]
        ))
        .expect_err("66 empty flow containers")
        .code(),
        sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT
    );
    let rendered = format!(
        "---\n# root document\n{}1{}",
        "[".repeat(65),
        "]".repeat(65)
    );
    assert_eq!(
        extract(&ExtractRequest::new(
            "[]",
            &rendered,
            ExtractFormat::Yaml,
            &[],
            &[]
        ))
        .expect_err("65 flow containers after a document marker")
        .code(),
        sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT
    );
}

#[test]
fn literal_block_indentation_is_text_and_rendered_depth_is_limited() {
    let mut literal = String::from("value: |\n");
    for level in 0..66 {
        writeln!(literal, "{}text", " ".repeat(level + 2)).unwrap();
    }
    let parsed = sc_composer::var_file::parse_input_value_contents(&literal).unwrap();
    assert_eq!(parsed["value"].as_str().unwrap().lines().count(), 66);
    extract(&ExtractRequest::new(
        &literal,
        &literal,
        ExtractFormat::Yaml,
        &[],
        &[],
    ))
    .expect("literal block indentation is text");
    let block = block_yaml(65, false);
    let error = extract(&ExtractRequest::new(
        "{}",
        &block,
        ExtractFormat::Yaml,
        &[],
        &[],
    ))
    .expect_err("rendered block depth limit");
    assert_eq!(error.code(), sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT);
}

#[test]
fn hundred_thousand_json_containers_return_input_limit_without_stack_overflow() {
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    for (template, rendered) in [(deep.as_str(), "[]"), ("[]", deep.as_str())] {
        let error = extract(&ExtractRequest::new(
            template,
            rendered,
            ExtractFormat::Json,
            &[],
            &[],
        ))
        .expect_err("bounded JSON parsing path");
        assert_eq!(error.code(), sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT);
        assert_eq!(
            error
                .detail::<sc_composer::ExtractionDiagnostic>()
                .unwrap()
                .kind,
            ExtractionDiagnosticKind::Malformed
        );
    }
    serde_json::from_str::<serde_json::Value>(&deep)
        .expect_err("unseeded JSON parsers retain their default recursion bound");
}

#[test]
fn nested_yaml_duplicate_keys_use_one_code() {
    let duplicate = "outer: {value: 1, value: 2}";
    for (template, rendered, code) in [
        (
            "outer: {value: 1}",
            duplicate,
            sc_composer::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY,
        ),
        (
            duplicate,
            "outer: {value: 1}",
            sc_composer::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY,
        ),
        (
            "[{}]",
            "[{value: 1, value: 2}]",
            sc_composer::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY,
        ),
    ] {
        let error = extract(&ExtractRequest::new(
            template,
            rendered,
            ExtractFormat::Yaml,
            &[],
            &[],
        ))
        .expect_err("nested duplicate classification");
        assert_eq!(error.code(), code);
    }
}
