//! Guards for extraction cleanup without changing format contracts.
use sc_composer::{ExtractFormat, ExtractRequest, extract};

#[test]
fn invalid_request_display_and_code_are_separate() {
    let error = sc_composer::codes::err_extract_invalid_request("controlled invalid request");
    assert_eq!(error.to_string(), "controlled invalid request");
    assert_eq!(
        error.code(),
        Some(sc_composer::codes::ERR_EXTRACT_INVALID_REQUEST)
    );
}

#[test]
fn null_mismatch_uses_generic_shape_mismatch_code() {
    for (format, template, rendered, code) in [
        (
            ExtractFormat::Json,
            "{\"value\":null}",
            "{\"value\":7}",
            sc_composer::codes::ERR_EXTRACT_JSON_SHAPE_MISMATCH,
        ),
        (
            ExtractFormat::Yaml,
            "value: null",
            "value: 7",
            sc_composer::codes::ERR_EXTRACT_YAML_SHAPE_MISMATCH,
        ),
    ] {
        let error =
            extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap_err();
        assert_eq!(error.code(), Some(code));
    }
}

#[test]
fn toml_array_length_mismatch_has_one_code() {
    for (template, rendered) in [
        ("values = [1, 2]", "values = [1]"),
        ("[[values]]\nx = 1\n[[values]]\nx = 2", "[[values]]\nx = 1"),
    ] {
        let error = extract(&ExtractRequest::new(
            template,
            rendered,
            ExtractFormat::Toml,
            &[],
            &[],
        ))
        .unwrap_err();
        assert_eq!(
            error.code(),
            Some(sc_composer::codes::ERR_EXTRACT_TOML_SHAPE_MISMATCH)
        );
    }
}
