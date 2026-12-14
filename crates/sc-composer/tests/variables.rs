use std::error::Error;

use sc_composer::{
    DiagnosticCode, RecoveryHintKind, VariableName, collect_variables, load_var_file,
    parse_var_file_contents,
};
use serde_json::json;

#[test]
fn explicit_sources_override_environment_in_file_and_inline_order() {
    let first =
        parse_var_file_contents(r#"{"name":"first","nested":{"ids":[1,true,null]}}"#).unwrap();
    let second = parse_var_file_contents("name: second\nleading: 012\n").unwrap();
    let values = collect_variables(
        [first, second],
        &[
            ("name".to_owned(), "inline-first".to_owned()),
            ("name".to_owned(), "inline-last".to_owned()),
            ("literal".to_owned(), "true".to_owned()),
        ],
        Some("APP_"),
        [
            ("APP_NAME".to_owned(), "environment".to_owned()),
            ("APP_OTHER".to_owned(), "kept".to_owned()),
            ("APP_RENDER_DATE".to_owned(), "2026-01-01".to_owned()),
            ("UNRELATED".to_owned(), "ignored".to_owned()),
        ],
    )
    .unwrap();
    assert_eq!(values[&VariableName::new("name").unwrap()], "inline-last");
    assert_eq!(values[&VariableName::new("other").unwrap()], "kept");
    assert_eq!(values[&VariableName::new("literal").unwrap()], "true");
    assert_eq!(values[&VariableName::new("leading").unwrap()], "012");
    assert_eq!(
        values[&VariableName::new("nested").unwrap()],
        json!({"ids": [1, true, null]})
    );
    assert_eq!(
        values[&VariableName::new("RENDER_DATE").unwrap()],
        "2026-01-01"
    );
    assert!(!values.contains_key(&VariableName::new("unrelated").unwrap()));
}

#[test]
fn loading_is_content_driven_and_preserves_read_error_context() {
    let path =
        std::env::temp_dir().join(format!("sc-composer-var-file-{}.json", std::process::id()));
    std::fs::write(&path, "enabled: true\nitems: [1, two]\n").unwrap();
    let values = load_var_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(values[&VariableName::new("enabled").unwrap()], true);
    assert_eq!(
        values[&VariableName::new("items").unwrap()],
        json!([1, "two"])
    );
    let error = load_var_file(&path).unwrap_err();
    assert_eq!(error.code(), DiagnosticCode::ErrConfigRead);
    assert!(error.source().is_some());
    assert!(matches!(
        &error.recovery_hints()[0].kind,
        RecoveryHintKind::InspectPath { path: target } if target.as_path() == path.as_path()
    ));
}
