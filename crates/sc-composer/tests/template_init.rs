use sc_composer::{
    ComposeError, DiagnosticCode, RecoveryHintKind, TemplateInitPass, VariableName, template_init,
};

#[test]
fn library_template_init_dry_run_and_write_preserve_single_pass_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("template.md");
    let original = "hello café world\n";
    std::fs::write(&path, original).unwrap();
    let passes = [TemplateInitPass {
        pass_number: 0,
        variables: vec![(VariableName::new("name").unwrap(), "café".to_owned())],
    }];
    let expected = "---\nrequired_variables:\n  - name\ndefaults: {}\nmetadata: {}\n---\nhello {{ name }} world\n";
    let preview = template_init(
        &path,
        &passes,
        sc_composer::TemplateInitOptions {
            force: false,
            dry_run: true,
        },
    )
    .unwrap();
    assert_eq!(preview.template_text, expected);
    assert!(!preview.changed);
    assert!(preview.would_change);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
    let written = template_init(
        &path,
        &passes,
        sc_composer::TemplateInitOptions {
            force: false,
            dry_run: false,
        },
    )
    .unwrap();
    assert!(written.changed);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
    let error = template_init(
        &path,
        &passes,
        sc_composer::TemplateInitOptions {
            force: false,
            dry_run: false,
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigReadonly));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
}

#[test]
fn library_template_init_validates_passes_before_io_and_keeps_path_recovery() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let path = root.join("missing.md");
    let error = template_init(
        &path,
        &[],
        sc_composer::TemplateInitOptions {
            force: false,
            dry_run: true,
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), Some(DiagnosticCode::ErrConfigParse));
    let ComposeError::Config(error) = error else {
        panic!("expected config error")
    };
    assert!(matches!(
        &error.recovery_hints()[0].kind,
        RecoveryHintKind::ReviewConfiguration { .. }
    ));
    let error = template_init(
        &path,
        &[TemplateInitPass::default()],
        sc_composer::TemplateInitOptions {
            force: false,
            dry_run: true,
        },
    )
    .unwrap_err();
    let ComposeError::Config(error) = error else {
        panic!("expected config error")
    };
    assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
    assert!(
        matches!(&error.recovery_hints()[0].kind, RecoveryHintKind::InspectPath { path: target } if target == &path)
    );
    assert!(
        std::error::Error::source(&error)
            .unwrap()
            .is::<std::io::Error>()
    );
}

#[test]
fn empty_replacement_value_returns_without_rewriting_body() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("input.txt");
    std::fs::write(&path, "known text").unwrap();
    let passes = [TemplateInitPass {
        pass_number: 1,
        variables: vec![(VariableName::new("empty").unwrap(), String::new())],
    }];
    let result = template_init(
        &path,
        &passes,
        sc_composer::TemplateInitOptions {
            force: false,
            dry_run: true,
        },
    )
    .unwrap();
    let parsed = sc_composer::parse_template_document(&result.template_text).unwrap();
    assert_eq!(parsed.body(), "known text");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "known text");
}
