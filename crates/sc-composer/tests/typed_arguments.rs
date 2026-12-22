//! Library-owned argument conversions and confinement provenance.
use std::collections::{BTreeSet, HashSet};
use std::fmt::{Debug, Display};

use sc_composer::{
    ComposePolicy, ComposeRequest, ConfiningRoot, ExtractFormat, JsonEscapeMode, ProfileKind,
    ProfileName, RootLabel, RuntimeKind, SkippedRoot, UnknownVariablePolicy, VariableName,
    expand_includes, parse_enum, resolve_template_path,
};
use serde_json::{Value, json};

fn document(error: &sc_error::Error) -> Value {
    serde_json::from_str(&error.to_json()).unwrap()
}

#[test]
fn validated_name_constructors_return_the_library_argument_document() {
    for (error, name, given) in [
        (VariableName::new("").unwrap_err(), "variable name", ""),
        (
            VariableName::try_from("bad name").unwrap_err(),
            "variable name",
            "bad name",
        ),
        (ProfileName::new("").unwrap_err(), "profile name", ""),
        (
            ProfileName::try_from("agent/name".to_owned()).unwrap_err(),
            "profile name",
            "agent/name",
        ),
    ] {
        let expected = sc_error::Error::argument(
            name,
            if name == "variable name" {
                "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'"
            } else {
                "a non-empty name without path separators"
            },
            given,
        );
        assert_eq!(error.to_json(), expected.to_json());
        assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
        assert!(!document(&error)["hints"].as_array().unwrap().is_empty());
    }
    // Returning coded errors does not tighten either name's accepted values.
    assert_eq!(
        VariableName::new("name.with-dash_2").unwrap().as_str(),
        "name.with-dash_2"
    );
    assert_eq!(
        ProfileName::new("profile with spaces").unwrap().as_str(),
        "profile with spaces"
    );
}

#[test]
fn variable_filter_errors_retain_the_named_argument_and_standard_hint() {
    for argument in ["include", "exclude"] {
        let error = VariableName::for_argument(argument, "bad name").unwrap_err();
        let expected = sc_error::Error::argument(
            argument,
            "a non-empty name containing only ASCII letters, digits, '.', '_' or '-'",
            "bad name",
        );
        assert_eq!(error.to_json(), expected.to_json());
        let value = document(&error);
        assert_eq!(
            value["details"]["argument"],
            json!({
                "name":argument,
                "expected":"a non-empty name containing only ASCII letters, digits, '.', '_' or '-'",
                "given":"bad name"
            })
        );
        assert!(
            value["hints"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .as_str()
                .unwrap()
                .contains(&format!("Pass `{argument}`"))
        );
        assert_eq!(
            VariableName::for_argument(argument, "valid_name").unwrap(),
            VariableName::new("valid_name").unwrap()
        );
    }
    assert_eq!(
        VariableName::new("bad name").unwrap_err().to_json(),
        VariableName::for_argument("variable name", "bad name")
            .unwrap_err()
            .to_json()
    );
}

#[test]
fn confining_root_new_keeps_the_io_path_and_native_source() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing");
    let error = ConfiningRoot::new(&missing).unwrap_err();
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    assert_eq!(
        document(&error)["details"]["path"],
        missing.to_string_lossy().as_ref()
    );
    assert!(
        std::error::Error::source(&error)
            .unwrap()
            .is::<std::io::Error>()
    );
}

#[test]
fn root_metadata_preserves_plain_path_serde_and_identity() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().canonicalize().unwrap();
    let root = ConfiningRoot::from_path_buf(path.clone());
    let mut policy = ComposePolicy::default();
    policy.allowed_roots.push(root.clone());
    policy.resolver_policy.root_labels.insert(
        path.clone(),
        RootLabel {
            name: "documents".into(),
            display_path: directory.path().to_path_buf(),
            source: "user config".into(),
        },
    );
    assert_eq!(
        serde_json::to_string(&root).unwrap(),
        serde_json::to_string(&path).unwrap()
    );
    assert!(
        serde_json::to_value(&policy.resolver_policy)
            .unwrap()
            .get("root_labels")
            .is_none()
    );
    let decoded: ConfiningRoot =
        serde_json::from_value(serde_json::to_value(&root).unwrap()).unwrap();
    assert_eq!(decoded, root);
    assert_eq!(
        root.cmp(&policy.allowed_roots[0]),
        std::cmp::Ordering::Equal
    );
    assert_eq!(
        HashSet::from([root.clone(), policy.allowed_roots[0].clone()]).len(),
        1
    );
    assert_eq!(
        BTreeSet::from([root, policy.allowed_roots[0].clone()]).len(),
        1
    );
}

#[test]
fn root_policy_keeps_name_and_source() {
    let directory = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = ConfiningRoot::new(directory.path()).unwrap();
    let mut policy = ComposePolicy::default();
    policy.resolver_policy.root_labels.insert(
        root.as_path().to_path_buf(),
        RootLabel {
            name: "workspace".into(),
            display_path: directory.path().to_path_buf(),
            source: "explicit caller".into(),
        },
    );
    let request = ComposeRequest::file(outside.path().join("escaped.j2"), root, policy);
    let error = resolve_template_path(&request).unwrap_err();
    assert_eq!(
        document(&error)["details"]["allowed_roots"],
        json!([
            {"name":"workspace", "path":directory.path(), "source":"explicit caller"}
        ])
    );
}

fn policy_with_roots(allowed: &std::path::Path) -> ComposePolicy {
    let mut policy = ComposePolicy::default();
    let canonical = allowed.canonicalize().unwrap();
    policy
        .allowed_roots
        .push(ConfiningRoot::from_path_buf(canonical.clone()));
    policy.resolver_policy.root_labels.insert(
        canonical,
        RootLabel {
            name: "documents".into(),
            display_path: allowed.to_path_buf(),
            source: "user config".into(),
        },
    );
    policy.resolver_policy.skipped_roots.push(SkippedRoot {
        name: "missing".into(),
        reason: "configured directory does not exist".into(),
    });
    policy
}

fn expected_roots(root: &ConfiningRoot, allowed: &std::path::Path) -> Value {
    json!([
        {"name":"root", "path":root.as_path(), "source":"enforced root"},
        {"name":"documents", "path":allowed, "source":"user config"}
    ])
}

#[test]
fn escape_error_carries_the_typed_roots_at_both_producers() {
    let workspace = tempfile::tempdir().unwrap();
    let allowed = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = ConfiningRoot::new(workspace.path()).unwrap();
    let policy = policy_with_roots(allowed.path());
    let request = ComposeRequest::file(
        outside.path().join("escape.j2"),
        root.clone(),
        policy.clone(),
    );
    let resolve_error = resolve_template_path(&request).unwrap_err();
    assert_eq!(resolve_error.code(), sc_composer::codes::ERR_RESOLVE_ESCAPE);
    let template = root.as_path().join("main.j2");
    std::fs::write(&template, "@<../escape.j2>\n").unwrap();
    let include_error = expand_includes(&template, &root, &policy).unwrap_err();
    assert_eq!(include_error.code(), sc_composer::codes::ERR_INCLUDE_ESCAPE);
    for error in [resolve_error, include_error] {
        let value = document(&error);
        assert_eq!(
            value["details"]["allowed_roots"],
            expected_roots(&root, allowed.path())
        );
        assert_eq!(
            value["details"]["skipped_roots"],
            json!([{"name":"missing", "reason":"configured directory does not exist"}])
        );
        assert!(!error.message().contains("Allowed roots"));
    }
}

#[test]
fn configured_enforced_root_is_first_without_duplicate_and_plain_roots_are_unlabelled() {
    let workspace = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let root = ConfiningRoot::new(workspace.path()).unwrap();
    let mut policy = ComposePolicy::default();
    let other_root = ConfiningRoot::new(other.path()).unwrap();
    policy.allowed_roots = vec![other_root.clone(), root.clone(), root.clone()];
    policy.resolver_policy.root_labels.insert(
        root.as_path().to_path_buf(),
        RootLabel {
            name: "workspace".into(),
            display_path: workspace.path().to_path_buf(),
            source: "project config".into(),
        },
    );
    let request = ComposeRequest::file(workspace.path().join("../escape.j2"), root, policy);
    let value = document(&resolve_template_path(&request).unwrap_err());
    assert_eq!(
        value["details"]["allowed_roots"],
        json!([
            {"name":"workspace", "path":workspace.path(), "source":"project config"},
            {"name":null, "path":other_root.as_path(), "source":null}
        ])
    );
    assert!(value["details"].get("skipped_roots").is_none());
}

fn enum_conversion<T>(name: &str, allowed: &[T])
where
    T: Copy + Debug + Display + PartialEq + serde::de::DeserializeOwned,
{
    for value in allowed {
        assert_eq!(
            parse_enum(name, &value.to_string(), allowed).unwrap(),
            *value
        );
    }
    let error = parse_enum::<T>(name, "not-a-wire", allowed).unwrap_err();
    let value = document(&error);
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
    assert_eq!(value["details"]["argument"]["name"], name);
    assert_eq!(value["details"]["argument"]["given"], "not-a-wire");
    assert_eq!(
        value["details"]["allowed"],
        json!(allowed.iter().map(ToString::to_string).collect::<Vec<_>>())
    );
}

#[test]
fn enum_parsers_return_allowed_values_in_the_library_error() {
    enum_conversion("runtime kind", RuntimeKind::ALL);
    enum_conversion("profile kind", ProfileKind::ALL);
    enum_conversion("unknown-variable policy", UnknownVariablePolicy::ALL);
    enum_conversion("JSON escape mode", JsonEscapeMode::ALL);
    enum_conversion("extraction format", ExtractFormat::ALL);
}

#[cfg(unix)]
#[test]
fn labelled_symlink_alias_keeps_includes_and_fingerprints_but_reports_display_paths() {
    use std::os::unix::fs::symlink;

    let workspace = tempfile::tempdir().unwrap();
    let documents = tempfile::tempdir().unwrap();
    let aliases = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = ConfiningRoot::new(workspace.path()).unwrap();
    let canonical_documents = documents.path().canonicalize().unwrap();
    let display_documents = aliases.path().join("documents-link");
    symlink(&canonical_documents, &display_documents).unwrap();
    std::fs::write(documents.path().join("part.j2"), "allowed content\n").unwrap();
    let template = root.as_path().join("main.j2");
    std::fs::write(
        &template,
        format!("@<{}>\n", display_documents.join("part.j2").display()),
    )
    .unwrap();

    let mut policy = ComposePolicy::default();
    policy
        .allowed_roots
        .push(ConfiningRoot::from_path_buf(canonical_documents.clone()));
    let baseline = expand_includes(&template, &root, &policy).unwrap();
    policy.resolver_policy.root_labels.insert(
        canonical_documents.clone(),
        RootLabel {
            name: "documents".into(),
            display_path: display_documents.clone(),
            source: "project config".into(),
        },
    );
    assert_eq!(policy.allowed_roots[0].as_path(), canonical_documents);
    assert_eq!(
        serde_json::to_value(&policy.allowed_roots[0]).unwrap(),
        json!(canonical_documents)
    );
    let expanded = expand_includes(&template, &root, &policy).unwrap();
    assert_eq!(expanded.text, baseline.text);
    assert_eq!(
        expanded.composition_fingerprint,
        baseline.composition_fingerprint
    );
    assert!(expanded.text.contains("allowed content"));

    let escaped = outside.path().join("private.j2");
    std::fs::write(&escaped, "private content\n").unwrap();
    std::fs::write(&template, format!("@<{}>\n", escaped.display())).unwrap();
    let error = expand_includes(&template, &root, &policy).unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_INCLUDE_ESCAPE);
    assert_eq!(
        document(&error)["details"]["allowed_roots"][1],
        json!({
            "name":"documents", "path":display_documents, "source":"project config"
        })
    );
    let request = ComposeRequest::file(escaped, root, policy);
    let error = resolve_template_path(&request).unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_RESOLVE_ESCAPE);
    assert_eq!(
        document(&error)["details"]["allowed_roots"][1]["path"],
        json!(display_documents)
    );
}

#[cfg(unix)]
#[test]
fn configured_primary_symlink_alias_is_reported_once_at_both_escape_producers() {
    use std::os::unix::fs::symlink;
    let workspace = tempfile::tempdir().unwrap();
    let aliases = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let canonical = workspace.path().canonicalize().unwrap();
    let display = aliases.path().join("workspace-link");
    symlink(&canonical, &display).unwrap();
    let root = ConfiningRoot::new(&display).unwrap();
    let mut policy = ComposePolicy {
        allowed_roots: vec![root.clone(), root.clone()],
        ..ComposePolicy::default()
    };
    policy.resolver_policy.root_labels.insert(
        canonical,
        RootLabel {
            name: "workspace".into(),
            display_path: display.clone(),
            source: "project config".into(),
        },
    );
    let escaped = outside.path().join("private.j2");
    std::fs::write(&escaped, "private").unwrap();
    let request = ComposeRequest::file(escaped.clone(), root.clone(), policy.clone());
    let resolve_error = resolve_template_path(&request).unwrap_err();
    let template = root.as_path().join("main.j2");
    std::fs::write(&template, format!("@<{}>\n", escaped.display())).unwrap();
    let include_error = expand_includes(&template, &root, &policy).unwrap_err();
    for error in [resolve_error, include_error] {
        assert_eq!(
            document(&error)["details"]["allowed_roots"],
            json!([
                {"name":"workspace", "path":display, "source":"project config"}
            ])
        );
    }
}
