use crate::support::*;

#[cfg(unix)]
fn assert_not_signaled(status: std::process::ExitStatus) {
    use std::os::unix::process::ExitStatusExt as _;
    assert_eq!(
        status.signal(),
        None,
        "sc-compose extract must return a controlled error instead of a signal"
    );
}

#[test]
fn extract_text_reports_inputs_values_provenance_and_confidence() {
    let (template, rendered) = extract_fixture("attributes", "xml");
    let output = extract_run(&template, &rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("confidence:"));
    assert!(stdout.contains("id: \"42\""));
    assert!(stdout.contains("name: \"Ada\""));
    assert!(stdout.contains("attribute"));
    assert!(!stdout.contains("<doc id=\"42\">"));
}

#[test]
fn extract_text_applies_repeatable_include_and_exclude_filters() {
    let (template, rendered) = extract_fixture("attributes", "xml");
    let output = sc_compose()
        .arg("extract")
        .arg(&template)
        .arg(&rendered)
        .arg("--include")
        .arg("name")
        .arg("--exclude")
        .arg("id")
        .run();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("name: \"Ada\""));
    assert!(!stdout.contains("id: \"42\""));
}

#[test]
fn extract_text_reports_empty_values_and_missing_occurrences_as_warnings() {
    let (template, rendered) = extract_fixture("entities-whitespace-empty", "xml");
    let output = extract_run(&template, &rendered, None, false);
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("empty: \"\""));

    let (template, rendered) = extract_fixture("missing-occurrence", "xml");
    let output = extract_run(&template, &rendered, None, false);
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("WARN_EXTRACT_NOT_OBSERVED"));
}

#[test]
fn extract_text_maps_failures_to_usage_exit_and_actionable_stderr() {
    for &(name, code) in EXTRACT_FAILURES {
        let (template, rendered) = extract_fixture(name, "xml");
        let output = extract_run(&template, &rendered, None, false);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(code));
    }

    let (template, rendered) = extract_fixture("same-variable-conflicting-occurrences", "xml");
    let output = extract_run(&template, &rendered, None, false);
    assert!(
        output.status.success(),
        "conflicting occurrences are a report diagnostic"
    );

    let output = sc_compose()
        .arg("extract")
        .arg(template)
        .arg(rendered)
        .arg("--include")
        .arg("bad/name")
        .run();
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("ERR_ARGUMENT"));

    let (ambiguous_template, ambiguous_rendered) = extract_fixture("ambiguous-adjacent", "xml");
    let output = sc_compose()
        .arg("extract")
        .arg(ambiguous_template)
        .arg(ambiguous_rendered)
        .run();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("ERR_EXTRACT_AMBIGUOUS"));
}

#[test]
fn json_error_envelope_carries_cause_and_hints() {
    let fixture = tempfile::tempdir().unwrap();
    let template = fixture.path().join("template.json.j2");
    let rendered = fixture.path().join("missing.json");
    write_file(&template, r#"{"name":"{{ name }}"}"#);

    let output = extract_run(&template, &rendered, None, true);

    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let error = &envelope["diagnostics"][0];
    assert_eq!(error["code"], "ERR_IO");
    assert_eq!(
        error["message"],
        format!("I/O failed: failed to access {}", rendered.display())
    );
    let causes = error["cause"].as_array().expect("cause chain array");
    assert_eq!(causes.len(), 1);
    assert!(!causes[0]["message"].as_str().unwrap().is_empty());
    let hints = error["hints"].as_array().expect("recovery hints array");
    assert_eq!(hints.len(), 2);
    assert_eq!(hints[0], format!("inspect {}", rendered.display()));
    assert_eq!(error["severity"], "error");
    assert_eq!(
        error["details"]["path"],
        rendered.to_string_lossy().as_ref()
    );
    assert_eq!(causes[0]["kind"], "NotFound");
    assert_eq!(hints[1], sc_error::standard::ERR_IO.hint());
}

#[test]
fn extract_text_reports_missing_input_paths() {
    let root = temp_root("extract-missing");
    let output = sc_compose()
        .arg("extract")
        .arg(root.join("missing-template.xml.j2"))
        .arg(root.join("missing-rendered.xml"))
        .run();

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ERR_IO"));
}

#[test]
fn extract_text_accepts_xml_declaration_comments_and_static_text_fixture() {
    let (template, rendered) = extract_fixture("declaration-comments", "xml");
    let output = extract_run(template, rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("value: \"Ada\""));
    assert!(stdout.contains("format: xml"));
}

#[test]
fn extract_text_reports_xml_dirty_prefix_recovery() {
    let (template, rendered) = extract_fixture("xml-dirty-prefix", "xml");
    let output = extract_run(template, rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("value: \"Ada\""));
    assert!(stdout.contains("WARN_EXTRACT_DIRTY_PREFIX_STRIPPED"));
}

#[test]
fn extract_text_covers_xml_dirty_prefix_block_and_rejection_corpus() {
    let (template, rendered) = extract_fixture("xml-dirty-prefix-blocks", "xml");
    let output = extract_run(template, rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("<code>Ada</code> and <message>accepted</message>"));
    assert!(stdout.contains("WARN_EXTRACT_DIRTY_PREFIX_STRIPPED"));

    for &(name, code) in XML_DIRTY_PREFIX_REJECTIONS {
        let (template, rendered) = extract_fixture(name, "xml");
        let output = extract_run(template, rendered, None, false);
        assert_eq!(output.status.code(), Some(2), "{name}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(code),
            "{name}: expected {code}, got {:?}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn extract_text_xml_block_format_emits_canonical_content_source() {
    let (template, rendered) = extract_fixture("xml-blocks", "xml");
    let output = extract_run(template, rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("description: \"Fix the XML extractor"));
    assert!(stdout.contains("references: \"<issue number=\\\"193\\\">Gap 1"));
    assert!(stdout.contains("element_content"));
}

#[test]
fn extract_text_uses_committed_repeated_sibling_fixture() {
    let (template, rendered) = extract_fixture("repeated-siblings", "xml");
    let output = extract_run(template, rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("first: \"A\""));
    assert!(stdout.contains("second: \"B\""));
    assert!(stdout.contains("/root[0]/item[0]"));
    assert!(stdout.contains("/root[0]/item[1]"));
}

#[test]
fn extract_text_uses_committed_static_prefix_suffix_fixture() {
    let (template, rendered) = extract_fixture("static-prefix-suffix", "xml");
    let output = extract_run(template, rendered, None, false);

    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("name: \"Ada\""));
}

#[test]
fn extract_text_supports_json_format_without_changing_xml_default() {
    let (template, rendered) = extract_fixture("json-atm-payload", "json");

    let output = extract_run(&template, &rendered, Some("json"), false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("action_name: \"execute the assigned task\""));
    assert!(stdout.contains(".actions[0].action"));
    assert!(stdout.contains("string_value"));
}

#[test]
fn extract_text_supports_yaml_format_and_skips_template_frontmatter() {
    let (template, rendered) = extract_fixture("yaml-atm-config", "yaml");
    let output = extract_run(template, rendered, Some("yaml"), false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("action_name: \"execute the assigned task\""));
    assert!(stdout.contains(".actions[0].action"));
    assert!(stdout.contains("string_scalar"));
}

#[test]
fn extract_text_supports_toml_format_and_array_of_table_paths() {
    let (template, rendered) = extract_fixture("toml-cargo-config", "toml");
    let output = extract_run(template, rendered, Some("toml"), false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("package_name: \"example-app\""));
    assert!(stdout.contains(".bin[1].name"));
    assert!(stdout.contains("string_value"));
}

#[test]
fn extract_text_supports_raw_markdown_format_and_text_spans() {
    let (template, rendered) = extract_fixture("markdown", "raw");
    let output = extract_run(template, rendered, Some("raw"), false);

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("title: \"Launch Plan\""));
    assert!(stdout.contains("text[2..13]@1:3"));
    assert!(stdout.contains("text_span"));
}

#[test]
#[cfg_attr(
    not(unix),
    ignore = "signal-based crash detection is implemented for unix targets only"
)]
fn extract_xml_deeply_nested_input_does_not_abort_the_process() {
    let root = temp_root("extract-xml-deep-nesting");
    let depth = 60_000;
    let mut template = String::from("<root>");
    let mut rendered = String::from("<root>");
    for _ in 0..depth {
        template.push_str("<a>");
        rendered.push_str("<a>");
    }
    template.push_str("{{ v }}");
    rendered.push('X');
    for _ in 0..depth {
        template.push_str("</a>");
        rendered.push_str("</a>");
    }
    template.push_str("</root>");
    rendered.push_str("</root>");

    let template_path = root.join("deep.xml.j2");
    let rendered_path = root.join("deep.xml");
    write_file(&template_path, &template);
    write_file(&rendered_path, &rendered);

    let output = sc_compose()
        .arg("extract")
        .arg(&template_path)
        .arg(&rendered_path)
        .arg("--format")
        .arg("xml")
        .run();

    #[cfg(unix)]
    assert_not_signaled(output.status);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("ERR_EXTRACT_INPUT_LIMIT"));
}

#[test]
fn extract_error_text_includes_library_cause() {
    use std::error::Error as _;
    let root = tempfile::tempdir().unwrap();
    let template = root.path().join("template.json.j2");
    let rendered = root.path().join("rendered.json");
    let source = r#"{"value": {{ value }}}"#;
    let output = r#"{"value": 7}"#;
    std::fs::write(&template, source).unwrap();
    std::fs::write(&rendered, output).unwrap();
    let error = sc_composer::extract(&sc_composer::ExtractRequest::new(
        source,
        output,
        sc_composer::ExtractFormat::Json,
        &[],
        &[],
    ))
    .unwrap_err();
    let cause = error.source().unwrap().to_string();
    let result = sc_compose()
        .arg("extract")
        .arg(&template)
        .arg(&rendered)
        .args(["--format", "json"])
        .run();
    assert_eq!(result.status.code(), Some(2));
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains(error.code().wire()), "{stderr}");
    assert_eq!(stderr.matches(&cause).count(), 1, "{stderr}");
    let result = sc_compose()
        .arg("extract")
        .arg(&template)
        .arg(&rendered)
        .args(["--format", "json", "--json"])
        .run();
    assert_eq!(result.status.code(), Some(2));
    let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let diagnostic = &value["diagnostics"][0];
    assert_eq!(diagnostic["code"], error.code().wire());
    let message = diagnostic["message"].as_str().unwrap();
    assert!(!message.contains(&cause), "{message}");
    let causes = diagnostic["cause"].as_array().unwrap();
    assert_eq!(
        causes
            .iter()
            .filter(|value| value["message"].as_str() == Some(cause.as_str()))
            .count(),
        1,
        "{causes:?}"
    );
}

#[test]
fn dirty_prefix_text_prints_the_json_warning_recovery() {
    let (template, rendered) = extract_fixture("xml-dirty-prefix", "xml");
    let json = extract_run(template.clone(), rendered.clone(), None, true);
    let plain = extract_run(template, rendered, None, false);
    assert!(json.status.success());
    assert!(plain.status.success());
    let document = parse_stdout(&json);
    let warning = document["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|warning| warning["code"] == "WARN_EXTRACT_DIRTY_PREFIX_STRIPPED")
        .expect("dirty prefix warning");
    let hints = warning["hints"].as_array().unwrap();
    assert!(!hints.is_empty());
    let text = String::from_utf8(plain.stdout).unwrap();
    for hint in hints {
        assert!(
            text.contains(&format!("recovery: {}", hint.as_str().unwrap())),
            "{text}"
        );
    }
}
