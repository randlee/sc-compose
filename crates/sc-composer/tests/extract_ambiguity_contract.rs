use sc_composer::{
    DiagnosticCode, ExtractFormat, ExtractRequest, ExtractionDiagnosticKind, extract,
};

#[test]
fn scalar_ambiguity_preserves_registered_code_and_kind() {
    for (format, template, rendered) in [
        (
            ExtractFormat::Xml,
            "<v>{{ first }}{{ second }}</v>",
            "<v>ab</v>",
        ),
        (ExtractFormat::Raw, "{{ first }}{{ second }}", "ab"),
        (
            ExtractFormat::Xml,
            "<v>{{ name }} END</v>",
            "<v>a END b END</v>",
        ),
        (ExtractFormat::Raw, "{{ name }} END", "a END b END"),
    ] {
        let error = extract(&ExtractRequest::new(template, rendered, format, &[], &[]))
            .expect_err("ambiguous scalar boundary");
        assert_eq!(error.code(), DiagnosticCode::ErrExtractAmbiguous);
        assert_eq!(
            error.diagnostic().unwrap().kind,
            ExtractionDiagnosticKind::Ambiguous
        );
    }
}
