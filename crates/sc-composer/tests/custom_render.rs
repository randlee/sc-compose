use std::collections::BTreeMap;

use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, NoopObserver, OutputFormat,
    VariableName, check_composed_output, compose_with_delimiters,
};
use serde_json::json;

#[test]
fn custom_delimiters_preserve_root_defaults_builtin_paths_and_explicit_precedence() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    let template = root.join("custom.md.j2");
    std::fs::write(&template, "---\ndefaults:\n  name: root\n---\n[[ name ]]|[[ TEMPLATE_NAME ]]|[[ HOSTNAME ]]|{{ untouched }}\n@<child.md.j2>").unwrap();
    std::fs::write(
        root.join("child.md.j2"),
        "---\ndefaults:\n  child: included\n---\n[[ child | default('missing') ]]",
    )
    .unwrap();
    let mut request = ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: template.clone(),
        },
        root: ConfiningRoot::new(&root).unwrap(),
        vars_input: BTreeMap::new(),
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy: ComposePolicy::default(),
    };
    request
        .vars_env
        .insert(VariableName::new("name").unwrap(), json!("env"));
    request
        .vars_input
        .insert(VariableName::new("name").unwrap(), json!("input"));
    request.vars_input.insert(
        VariableName::new("HOSTNAME").unwrap(),
        json!("provided-host"),
    );
    let result = compose_with_delimiters(&request, "[[", "]]", &mut NoopObserver).unwrap();
    let resolved = sc_composer::to_forward_slash(&result.resolve_result.resolved_path);
    assert_eq!(
        result.rendered_text,
        format!("input|{resolved}|provided-host|{{{{ untouched }}}}\nmissing")
    );
    let checked = check_composed_output(&request, &result, false).unwrap();
    assert_eq!(checked.body(), result.rendered_text);
    assert_eq!(checked.meta().output_format(), OutputFormat::Text);
    let name = VariableName::new("name").unwrap();
    request.vars_input.remove(&name);
    request.vars_env.remove(&name);
    request.vars_input.insert(
        VariableName::new("TEMPLATE_NAME").unwrap(),
        json!("caller-name"),
    );
    let defaults = compose_with_delimiters(&request, "[[", "]]", &mut NoopObserver).unwrap();
    assert_eq!(
        defaults.rendered_text,
        "root|caller-name|provided-host|{{ untouched }}\nmissing"
    );
}

#[test]
fn shared_output_check_preserves_format_policy() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    let request = ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: "output.xml.j2".into(),
        },
        root: ConfiningRoot::new(&root).unwrap(),
        vars_input: BTreeMap::new(),
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy: ComposePolicy::default(),
    };
    let mut result = sc_composer::ComposeResult {
        rendered_text: "<unclosed>".to_owned(),
        failing_pass: Some(2),
        resolve_result: sc_composer::ResolveResult {
            resolved_path: "output.xml.j2".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    check_composed_output(&request, &result, false).unwrap();
    check_composed_output(&request, &result, true).unwrap();
    let json_path = root.join("output.json.j2");
    std::fs::write(&json_path, "{}\n").unwrap();
    result.resolve_result.resolved_path = json_path;
    let error = check_composed_output(&request, &result, false).unwrap_err();
    assert!(matches!(
        std::error::Error::source(&error)
            .and_then(|source| source.downcast_ref::<sc_composer::OutputCheckError>())
            .unwrap()
            .reason,
        sc_composer::OutputCheckReason::InvalidJson { .. }
    ));
    result.rendered_text = r#"{"valid":true}"#.to_owned();
    assert_eq!(
        check_composed_output(&request, &result, false)
            .unwrap()
            .body(),
        result.rendered_text
    );
}
