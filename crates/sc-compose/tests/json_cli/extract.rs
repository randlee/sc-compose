use crate::support::*;

#[test]
fn extract_json_is_a_clean_envelope_with_values_and_provenance() {
    let (template, rendered) = extract_fixture("attributes", "xml");
    let output = extract_run(&template, &rendered, None, true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "JSON must remain stdout-clean");
    let value = crate::support::json_ok(&output);
    assert_eq!(value["payload"]["format"], "xml");
    assert_eq!(value["payload"]["values"]["id"], "42");
    assert_eq!(value["payload"]["values"]["name"], "Ada");
    assert!(value["payload"]["confidence"].is_f64());
    assert_eq!(
        value["payload"]["warnings"].as_array().map(Vec::len),
        Some(0)
    );
    assert_eq!(value["diagnostics"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        value["payload"]["occurrences"][0]["source"]["kind"],
        "attribute"
    );
}

#[test]
fn extract_json_preserves_filters_empty_values_and_warnings() {
    let (template, rendered) = extract_fixture("entities-whitespace-empty", "xml");
    let output = sc_compose()
        .arg("extract")
        .arg(&template)
        .arg(&rendered)
        .arg("--include")
        .arg("empty")
        .arg("--json")
        .run();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_eq!(value["payload"]["values"]["empty"], "");
    assert!(value["payload"]["values"].get("value").is_none());

    let (template, rendered) = extract_fixture("missing-occurrence", "xml");
    let output = extract_run(&template, &rendered, None, true);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_eq!(
        value["payload"]["warnings"][0]["code"],
        "WARN_EXTRACT_NOT_OBSERVED"
    );
    assert_eq!(value["diagnostics"][0]["code"], "WARN_EXTRACT_NOT_OBSERVED");
}

#[test]
fn extract_json_maps_expected_failures_without_logs_or_backtraces() {
    for &(name, code) in EXTRACT_FAILURES {
        let (template, rendered) = extract_fixture(name, "xml");
        let output = extract_run(&template, &rendered, None, true);
        assert_eq!(output.status.code(), Some(2));
        assert!(
            output.stderr.is_empty(),
            "expected failure must be JSON-clean"
        );
        crate::support::json_err(&output, 2, code);
        assert!(!String::from_utf8_lossy(&output.stdout).contains("backtrace"));
    }

    let root = temp_root("extract-json-missing");
    let output = sc_compose()
        .arg("extract")
        .arg(root.join("missing-template.xml.j2"))
        .arg(root.join("missing-rendered.xml"))
        .arg("--json")
        .run();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_first_code(&value, "ERR_IO");

    let (ambiguous_template, ambiguous_rendered) = extract_fixture("ambiguous-adjacent", "xml");
    let output = sc_compose()
        .arg("extract")
        .arg(ambiguous_template)
        .arg(ambiguous_rendered)
        .arg("--json")
        .run();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_first_code(&value, "ERR_EXTRACT_AMBIGUOUS");
}

#[test]
fn extract_json_rejects_xml_block_dynamic_element_names() {
    let (template, rendered) = extract_fixture("xml-block-dynamic-name", "xml");
    let output = extract_run(template, rendered, None, true);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_first_code(&value, "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME");
}

#[test]
fn extract_json_accepts_xml_declaration_comments_and_static_text_fixture() {
    let (template, rendered) = extract_fixture("declaration-comments", "xml");
    let output = extract_run(template, rendered, None, true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_eq!(value["payload"]["values"]["value"], "Ada");
    assert_eq!(
        value["payload"]["warnings"].as_array().map(Vec::len),
        Some(0)
    );
}

#[test]
fn extract_json_reports_xml_dirty_prefix_recovery() {
    let (template, rendered) = extract_fixture("xml-dirty-prefix", "xml");
    let output = extract_run(template, rendered, None, true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_eq!(value["payload"]["values"]["value"], "Ada");
    assert_eq!(
        value["payload"]["warnings"][0]["code"],
        "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED"
    );
}

#[test]
fn extract_json_covers_xml_dirty_prefix_block_and_rejection_corpus() {
    let (template, rendered) = extract_fixture("xml-dirty-prefix-blocks", "xml");
    let output = extract_run(template, rendered, None, true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = parse_stdout(&output);
    assert_eq!(
        value["payload"]["values"]["content"],
        "<code>Ada</code> and <message>accepted</message>"
    );
    assert_eq!(
        value["payload"]["warnings"][0]["code"],
        "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED"
    );

    for &(name, code) in XML_DIRTY_PREFIX_REJECTIONS {
        let (template, rendered) = extract_fixture(name, "xml");
        let output = extract_run(template, rendered, None, true);
        assert_eq!(output.status.code(), Some(2), "{name}: {output:?}");
        assert!(output.stderr.is_empty());
        let value = parse_stdout(&output);
        assert_first_code(&value, code);
    }
}

#[test]
fn extract_json_format_emits_json_paths_and_sources() {
    let (template, rendered) = extract_fixture("json-atm-payload", "json");

    let output = extract_run(&template, &rendered, Some("json"), true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "JSON must remain stdout-clean");
    let value = crate::support::json_ok(&output);
    assert_eq!(value["payload"]["format"], "json");
    assert_eq!(
        value["payload"]["values"]["action_name"],
        "execute the assigned task"
    );
    assert_eq!(
        value["payload"]["occurrences"][0]["source"]["kind"],
        "string_value"
    );
    let action_occurrence = value["payload"]["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|occurrence| occurrence["variable"] == "action_name")
        .unwrap();
    assert_eq!(action_occurrence["path"][0]["kind"], "object_key");
    assert_eq!(action_occurrence["path"][1]["kind"], "array_index");
    assert_eq!(action_occurrence["path"][2]["kind"], "object_key");
}

#[test]
fn extract_json_format_maps_malformed_input_to_json_diagnostic() {
    let (template, rendered) = extract_fixture("json-malformed", "json");

    let output = extract_run(&template, &rendered, Some("json"), true);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        output.stderr.is_empty(),
        "JSON failures must remain stdout-clean"
    );
    let value = parse_stdout(&output);
    assert_first_code(&value, "ERR_EXTRACT_JSON_MALFORMED");
}

#[test]
fn extract_json_yaml_format_emits_paths_sources_and_clean_envelope() {
    let (template, rendered) = extract_fixture("yaml-atm-config", "yaml");
    let output = extract_run(template, rendered, Some("yaml"), true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = crate::support::json_ok(&output);
    assert_eq!(value["payload"]["format"], "yaml");
    assert_eq!(
        value["payload"]["values"]["action_name"],
        "execute the assigned task"
    );
    assert_eq!(
        value["payload"]["occurrences"]
            .as_array()
            .unwrap()
            .iter()
            .find(|occurrence| occurrence["variable"] == "action_name")
            .unwrap()["source"]["kind"],
        "string_scalar"
    );
}

#[test]
fn extract_json_toml_format_emits_paths_sources_and_clean_envelope() {
    let (template, rendered) = extract_fixture("toml-cargo-config", "toml");
    let output = extract_run(template, rendered, Some("toml"), true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = crate::support::json_ok(&output);
    assert_eq!(value["payload"]["format"], "toml");
    assert_eq!(
        value["payload"]["values"]["second_bin_name"],
        "example-tool"
    );
    let occurrence = value["payload"]["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|occurrence| occurrence["variable"] == "second_bin_name")
        .unwrap();
    assert_eq!(occurrence["source"]["kind"], "string_value");
    assert_eq!(occurrence["path"][0]["kind"], "table_key");
    assert_eq!(occurrence["path"][1]["kind"], "array_index");
    assert_eq!(occurrence["path"][2]["kind"], "table_key");
}

#[test]
fn extract_json_toml_repeated_tables_preserves_each_array_index() {
    let (template, rendered) = extract_fixture("toml-repeated-tables", "toml");
    let output = extract_run(&template, &rendered, Some("toml"), true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = crate::support::json_ok(&output);
    assert_eq!(
        value["payload"]["values"]["first_target"],
        "aarch64-apple-darwin"
    );
    assert_eq!(
        value["payload"]["values"]["second_target"],
        "x86_64-pc-windows-msvc"
    );
    let occurrences = value["payload"]["occurrences"].as_array().unwrap();
    let second_target = occurrences
        .iter()
        .find(|occurrence| occurrence["variable"] == "second_target")
        .unwrap();
    assert_eq!(second_target["path"][0]["key"], "release_targets");
    assert_eq!(second_target["path"][1]["kind"], "array_index");
    assert_eq!(second_target["path"][1]["index"], 1);
}

#[test]
fn extract_json_raw_format_emits_text_spans_and_clean_envelope() {
    let (template, rendered) = extract_fixture("markdown", "raw");
    let output = extract_run(template, rendered, Some("raw"), true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = crate::support::json_ok(&output);
    assert_eq!(value["payload"]["format"], "raw");
    assert_eq!(value["payload"]["values"]["title"], "Launch Plan");
    let occurrence = value["payload"]["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|occurrence| occurrence["variable"] == "title")
        .unwrap();
    assert_eq!(occurrence["source"]["kind"], "text_span");
    assert_eq!(occurrence["path"][0]["byte_start"], 2);
    assert_eq!(occurrence["path"][0]["byte_end"], 13);
    assert_eq!(occurrence["path"][0]["line"], 1);
    assert_eq!(occurrence["path"][0]["column"], 3);
}

#[test]
fn extract_json_xml_block_format_emits_canonical_content_source() {
    let (template, rendered) = extract_fixture("xml-blocks", "xml");
    let output = extract_run(template, rendered, None, true);

    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    let value = crate::support::json_ok(&output);
    assert_eq!(value["payload"]["format"], "xml");
    assert_eq!(
        value["payload"]["values"]["description"],
        "Fix the XML extractor in <code>sc-compose</code> and preserve &amp; review evidence."
    );
    let occurrence = value["payload"]["occurrences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|occurrence| occurrence["variable"] == "references")
        .unwrap();
    assert_eq!(occurrence["source"]["kind"], "element_content");
    assert_eq!(
        occurrence["rendered_text"],
        value["payload"]["values"]["references"]
    );
}

#[test]
fn extract_json_raw_format_reports_static_mismatch() {
    let (template, rendered) = extract_fixture("markdown-static-mismatch", "raw");
    let output = extract_run(template, rendered, Some("raw"), true);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stderr.is_empty(), "JSON must remain stdout-clean");
    crate::support::json_err(&output, 2, "ERR_EXTRACT_RAW_STATIC_MISMATCH");
}

#[test]
fn duplicate_structured_key_cause_is_present_once_in_diagnostic() {
    let root = temp_root("duplicate-key-cause");
    for (format, template_text, rendered_text, code) in [
        (
            "json",
            r#"{"name":"{{ name }}"}"#,
            r#"{"name":"Ada","name":"Grace"}"#,
            "ERR_EXTRACT_JSON_DUPLICATE_KEY",
        ),
        (
            "toml",
            "name = \"{{ name }}\"",
            "name = \"Ada\"\nname = \"Grace\"",
            "ERR_EXTRACT_TOML_DUPLICATE_KEY",
        ),
    ] {
        let template = root.join(format!("template.{format}.j2"));
        let rendered = root.join(format!("rendered.{format}"));
        write_file(&template, template_text);
        write_file(&rendered, rendered_text);
        let output = extract_run(&template, &rendered, Some(format), true);
        assert!(!output.status.success(), "{output:?}");
        let value = parse_stdout(&output);
        let diagnostic = value["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["severity"] == "error")
            .unwrap();
        assert_eq!(diagnostic["code"], code);
        let causes = diagnostic["cause"]
            .as_array()
            .expect("duplicate key source is retained");
        let cause = causes.last().unwrap()["message"].as_str().unwrap();
        let combined = format!(
            "{} {}",
            diagnostic["message"].as_str().unwrap(),
            causes
                .iter()
                .map(|item| item["message"].as_str().unwrap())
                .collect::<Vec<_>>()
                .join(" ")
        );
        assert_eq!(combined.matches(cause).count(), 1, "{combined}");
    }
}
