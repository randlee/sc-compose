//! Contract regressions for phase-Z extraction quirks.
use sc_composer::{ExtractFormat, ExtractRequest, VariableName, extract};

#[test]
fn string_placeholder_rendered_as_typed_value_is_shape_mismatch_in_every_format() {
    for (format, template, rendered, code) in [
        (
            ExtractFormat::Json,
            r#"{"value":"{{ value }}"}"#,
            r#"{"value":7}"#,
            "ERR_EXTRACT_JSON_SHAPE_MISMATCH",
        ),
        (
            ExtractFormat::Toml,
            "value = \"{{ value }}\"",
            "value = 7",
            "ERR_EXTRACT_TOML_SHAPE_MISMATCH",
        ),
        (
            ExtractFormat::Yaml,
            "value: \"{{ value }}\"",
            "value: 7",
            "ERR_EXTRACT_YAML_SHAPE_MISMATCH",
        ),
        (
            ExtractFormat::Yaml,
            "value: \"{{ value }}\"",
            "value: null",
            "ERR_EXTRACT_YAML_SHAPE_MISMATCH",
        ),
    ] {
        let error =
            extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap_err();
        assert_eq!(error.code().unwrap().wire(), code, "{format:?}: {error}");
    }
}

#[test]
fn raw_static_mismatch_uses_static_mismatch_code() {
    let error = extract(&ExtractRequest::new(
        "Hello {{ name }}",
        "Goodbye Ada",
        ExtractFormat::Raw,
        &[],
        &[],
    ))
    .unwrap_err();
    assert_eq!(
        error.code().unwrap().wire(),
        "ERR_EXTRACT_RAW_STATIC_MISMATCH"
    );
}

#[test]
fn adjacent_placeholders_are_err_extract_ambiguous_in_every_format() {
    for (format, template, rendered) in [
        (ExtractFormat::Raw, "{{ first }}{{ second }}", "AB"),
        (
            ExtractFormat::Json,
            r#"{"value":"{{ first }}{{ second }}"}"#,
            r#"{"value":"AB"}"#,
        ),
        (
            ExtractFormat::Yaml,
            "value: \"{{ first }}{{ second }}\"",
            "value: AB",
        ),
        (
            ExtractFormat::Toml,
            "value = \"{{ first }}{{ second }}\"",
            "value = \"AB\"",
        ),
        (
            ExtractFormat::Xml,
            "<x>{{ first }}{{ second }}</x>",
            "<x>AB</x>",
        ),
    ] {
        let error =
            extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap_err();
        assert_eq!(
            error.code().unwrap().wire(),
            "ERR_EXTRACT_AMBIGUOUS",
            "{format:?}: {error}"
        );
    }
}

#[test]
fn repeated_structural_paths_keep_format_specific_ambiguity() {
    for (format, template, rendered, code) in [
        (
            ExtractFormat::Json,
            r#"{"first":"{{ name }}","second":"{{ name }}"}"#,
            r#"{"first":"Ada","second":"Ada"}"#,
            "ERR_EXTRACT_JSON_AMBIGUOUS",
        ),
        (
            ExtractFormat::Yaml,
            "first: '{{ name }}'\nsecond: '{{ name }}'",
            "first: Ada\nsecond: Ada",
            "ERR_EXTRACT_YAML_AMBIGUOUS",
        ),
        (
            ExtractFormat::Toml,
            "first = '{{ name }}'\nsecond = '{{ name }}'",
            "first = 'Ada'\nsecond = 'Ada'",
            "ERR_EXTRACT_TOML_AMBIGUOUS",
        ),
    ] {
        let report = extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap();
        assert!(
            report.diagnostics.iter().any(|d| d.code.wire() == code),
            "{format:?}: {:?}",
            report.diagnostics
        );
    }
}

#[test]
fn quoted_numbers_remain_extractable_strings_in_every_structural_format() {
    let value = VariableName::new("value").unwrap();
    for (format, template, rendered) in [
        (
            ExtractFormat::Json,
            r#"{"value":"{{ value }}"}"#,
            r#"{"value":"7"}"#,
        ),
        (ExtractFormat::Yaml, "value: '{{ value }}'", "value: '7'"),
        (ExtractFormat::Toml, "value = '{{ value }}'", "value = '7'"),
    ] {
        let report = extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap();
        assert_eq!(
            report.values.get(&value).map(String::as_str),
            Some("7"),
            "{format:?}"
        );
    }
}
