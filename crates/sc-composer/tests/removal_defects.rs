//! Reproductions for removal-sweep defects using controlled inputs.
use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, ExtractFormat, ExtractRequest,
    Renderer, check_composed_output, compose, extract, parse_template_document,
};
use std::collections::BTreeMap;
use std::error::Error as _;
use std::fmt::Write as _;

fn request(root: &std::path::Path, name: &str, source: &str) -> ComposeRequest {
    std::fs::write(root.join(name), source).unwrap();
    ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: name.into(),
        },
        root: ConfiningRoot::new(root).unwrap(),
        vars_input: BTreeMap::new(),
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy: ComposePolicy::default(),
    }
}

#[test]
fn invalid_optional_variable_names_are_skipped() {
    let parsed = parse_template_document(
        "---\nvariables:\n  invalid name:\n    required: false\n---\nhello",
    )
    .unwrap();
    assert!(parsed.passes()[0].declared_variables().is_empty());
    let rendered = Renderer::new()
        .render_named(
            "template.j2",
            parsed.body(),
            BTreeMap::<String, String>::new(),
        )
        .unwrap();
    assert_eq!(rendered, "hello");
}

#[test]
fn yaml_safe_round_trips_control_characters() {
    let value = "\0\u{1}\u{8}\u{c}\u{1b}\u{7f}\u{85}";
    let rendered = Renderer::new()
        .render_named(
            "output.yaml.j2",
            "value: {{ value | yaml_safe }}",
            BTreeMap::from([("value", value)]),
        )
        .unwrap();
    let decoded: serde_yaml::Value =
        serde_yaml::from_str(&rendered).expect("yaml_safe must produce legal YAML");
    assert_eq!(decoded["value"].as_str(), Some(value));
}

#[test]
fn yaml_block_depth_has_the_input_limit_code_for_both_sources() {
    let mut deep = String::new();
    for depth in 0..64 {
        writeln!(deep, "{}level:", "  ".repeat(depth)).unwrap();
    }
    writeln!(deep, "{}leaf: value", "  ".repeat(64)).unwrap();
    for (template, rendered) in [(deep.as_str(), "value: ok"), ("value: ok", deep.as_str())] {
        let error = extract(&ExtractRequest::new(
            template,
            rendered,
            ExtractFormat::Yaml,
            &[],
            &[],
        ))
        .unwrap_err();
        assert_eq!(
            error.code(),
            Some(sc_composer::codes::ERR_EXTRACT_INPUT_LIMIT)
        );
    }
}

#[test]
fn nested_yaml_duplicates_have_the_duplicate_code_for_both_sources() {
    for duplicate in [
        "outer:\n  value: first\n  value: second\n",
        "outer:\n  - value: first\n    value: second\n",
    ] {
        for (template, rendered) in [(duplicate, "value: ok"), ("value: ok", duplicate)] {
            let error = extract(&ExtractRequest::new(
                template,
                rendered,
                ExtractFormat::Yaml,
                &[],
                &[],
            ))
            .unwrap_err();
            assert_eq!(
                error.code(),
                Some(sc_composer::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY)
            );
        }
    }
}

#[test]
fn checked_render_does_not_hide_template_read_failure() {
    let directory = tempfile::tempdir().unwrap();
    let request = request(directory.path(), "input.json.j2", "{\"value\": 7}");
    let result = compose(&request).unwrap();
    std::fs::remove_file(directory.path().join("input.json.j2")).unwrap();
    let checked = check_composed_output(&request, &result, true);
    assert!(
        checked.is_err(),
        "missing template metadata must not silently use auto mode"
    );
    let error = checked.unwrap_err();
    assert_eq!(error.code(), Some(sc_composer::codes::ERR_CONFIG_READ));
    assert!(error.source().is_some(), "retain native read cause");
}

#[test]
fn required_declaration_locations_follow_flow_and_stacked_headers() {
    for (source, line, column) in [
        (
            "---\nrequired_variables:\n  - missing\n---\n{{ missing }}",
            3,
            5,
        ),
        (
            "---\nrequired_variables: [\"missing\"]\n---\n{{ missing }}",
            2,
            22,
        ),
        (
            "---\nrequired_variables: [missing]\n---\n{{ missing }}",
            2,
            22,
        ),
        (
            "---\npass: 1\nmetadata: {description: second}\n---\n---\npass: 2\nrequired_variables: [second]\n---\n{{{ second }}}",
            7,
            22,
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let request = request(directory.path(), "input.md.j2", source);
        let report = sc_composer::validate(&request).unwrap();
        let diagnostic = report
            .errors
            .iter()
            .find(|d| d.code == sc_composer::codes::ERR_VAL_MISSING_REQUIRED)
            .unwrap();
        assert_eq!(diagnostic.line, Some(line));
        assert_eq!(diagnostic.column, Some(column));
    }
}
