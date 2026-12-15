//! Guards for extraction cleanup without changing format contracts.
use sc_composer::{DiagnosticCode, ExtractError, ExtractFormat, ExtractRequest, extract};

#[test]
fn invalid_request_display_and_code_are_separate() {
    let error = ExtractError::InvalidRequest {
        code: DiagnosticCode::ErrExtractInvalidRequest,
        message: "controlled invalid request".into(),
        recovery_hints: Vec::new(),
        source: None,
    };
    assert_eq!(error.to_string(), "controlled invalid request");
    assert_eq!(error.code(), DiagnosticCode::ErrExtractInvalidRequest);
}

#[test]
fn null_mismatch_uses_generic_shape_mismatch_code() {
    for (format, template, rendered, code) in [
        (
            ExtractFormat::Json,
            "{\"value\":null}",
            "{\"value\":7}",
            DiagnosticCode::ErrExtractJsonShapeMismatch,
        ),
        (
            ExtractFormat::Yaml,
            "value: null",
            "value: 7",
            DiagnosticCode::ErrExtractYamlShapeMismatch,
        ),
    ] {
        let error =
            extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap_err();
        assert_eq!(error.code(), code);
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
        assert_eq!(error.code(), DiagnosticCode::ErrExtractTomlShapeMismatch);
    }
}
