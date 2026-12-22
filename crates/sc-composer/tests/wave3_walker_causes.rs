//! Regressions for workspace discovery and diagnostic causes.
use std::fs;
use std::path::Path;

use sc_composer::{
    RecoveryHintKind, init_workspace, lint_repository_report, lint_repository_templates,
};

const BROKEN: &str = "---\nrequired_variables: [\n---\n{}\n";

fn write(path: &Path, source: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, source).unwrap();
}

#[test]
fn init_validates_templates_under_nested_lint_exclusions() {
    for directory in [
        "nested/reports",
        "nested/.git",
        "nested/target",
        "nested/.sc",
        "reports",
        ".sc",
    ] {
        let root = tempfile::tempdir().unwrap();
        write(&root.path().join(directory).join("bad.j2"), BROKEN);
        let result = init_workspace(root.path(), true).unwrap();
        assert!(!result.validation_passed, "init skipped {directory}");
    }
}

#[test]
fn root_init_exclusions_and_recursive_lint_exclusions_are_preserved() {
    let root = tempfile::tempdir().unwrap();
    for directory in [".git", "target"] {
        write(&root.path().join(directory).join("bad.json.j2"), BROKEN);
    }
    assert!(init_workspace(root.path(), true).unwrap().validation_passed);
    for directory in [
        "nested/reports",
        "nested/.git",
        "nested/target",
        "nested/.sc",
    ] {
        write(&root.path().join(directory).join("bad.json.j2"), BROKEN);
    }
    lint_repository_templates(root.path(), &[]).unwrap();
}

#[test]
fn init_frontmatter_diagnostic_keeps_parser_reason_and_line() {
    let root = tempfile::tempdir().unwrap();
    write(&root.path().join("bad.j2"), BROKEN);
    let result = init_workspace(root.path(), true).unwrap();
    assert!(!result.validation_passed);
    let message = &result.recommendations[0].message;
    assert!(message.contains("line"), "{message}");
    assert!(
        message.contains("expected") || message.contains("did not find"),
        "{message}"
    );
}

#[cfg(unix)]
#[test]
fn linked_directory_is_scanned_by_init_and_template_contracts() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let hidden = root.path().join(".git/linked-source");
    write(&hidden.join("bad.json.j2"), BROKEN);
    symlink(&hidden, root.path().join("linked")).unwrap();
    let initialized = init_workspace(root.path(), true).unwrap();
    assert!(
        !initialized.validation_passed,
        "init skipped linked template"
    );
    assert!(
        lint_repository_templates(root.path(), &[]).is_err(),
        "lint skipped linked template"
    );
}

#[cfg(unix)]
#[test]
fn template_contracts_scan_linked_directories() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let hidden = root.path().join(".git/linked-source");
    write(&hidden.join("bad.json.j2"), BROKEN);
    symlink(&hidden, root.path().join("linked")).unwrap();
    assert!(
        lint_repository_templates(root.path(), &[]).is_err(),
        "lint skipped linked template"
    );
}

#[cfg(unix)]
#[test]
fn self_link_cycle_has_one_template_occurrence() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    write(&root.path().join("valid.j2"), "hello\n");
    symlink(root.path(), root.path().join("self")).unwrap();
    let result = init_workspace(root.path(), true).unwrap();
    assert_eq!(result.scanned_templates.len(), 1);
    assert!(result.validation_passed);
}

#[test]
fn json_duplicate_key_error_names_the_key_without_enum_debug() {
    let request = sc_composer::extract::ExtractRequest::new(
        r#"{"name":"{{ name }}"}"#,
        r#"{"name":"first","name":"second"}"#,
        sc_composer::extract::ExtractFormat::Json,
        &[],
        &[],
    );
    let error = sc_composer::extract::extract(&request).unwrap_err();
    let message = error
        .detail::<sc_composer::ExtractionDiagnostic>()
        .unwrap()
        .message
        .clone();
    assert!(message.contains("name"), "{message}");
    assert!(!message.contains("String("), "{message}");
}

#[test]
fn lint_artifact_write_error_names_path_and_recovery_hint() {
    let root = tempfile::tempdir().unwrap();
    let artifact = root
        .path()
        .join("reports/latest/sc-lint/raw/template-contracts.json");
    fs::create_dir_all(&artifact).unwrap();
    let error = lint_repository_report(root.path(), &[]).unwrap_err();
    assert_eq!(error.class(), sc_error::standard::IO);
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    assert!(
        error.message().contains(&artifact.display().to_string()),
        "{error}"
    );
    assert!(sc_composer::recovery_hints(&error).iter().any(
        |hint| matches!(&hint.kind, RecoveryHintKind::InspectPath { path } if path == &artifact)
    ));
}
