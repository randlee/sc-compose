use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, NoopObserver, VariableName,
    VariableSource, compose_with_delimiters,
};
use std::collections::BTreeMap;

fn request(root: &std::path::Path) -> ComposeRequest {
    ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: "root.md.j2".into(),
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
fn custom_template_name_is_the_filename() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("root.md.j2"), "[[ TEMPLATE_NAME ]]").unwrap();
    let result =
        compose_with_delimiters(&request(dir.path()), "[[", "]]", &mut NoopObserver).unwrap();
    assert_eq!(result.rendered_text, "root.md.j2");
}

#[test]
fn custom_included_default_matches_its_reported_source() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("root.md.j2"), "@<child.md.j2>").unwrap();
    std::fs::write(
        dir.path().join("child.md.j2"),
        "---\ndefaults:\n  child: included\n---\n[[ child | default('missing') ]]",
    )
    .unwrap();
    let result =
        compose_with_delimiters(&request(dir.path()), "[[", "]]", &mut NoopObserver).unwrap();
    assert_eq!(result.rendered_text, "included");
    assert_eq!(
        result.variable_sources[&VariableName::new("child").unwrap()],
        VariableSource::IncludedDefault
    );
}

#[test]
fn standard_and_custom_delimiters_report_identical_variable_sources() {
    let dir = tempfile::tempdir().unwrap();
    let root_template = dir.path().join("root.md.j2");
    let child = dir.path().join("child.md.j2");
    std::fs::write(&root_template, "{{ TEMPLATE_NAME }}\n@<child.md.j2>").unwrap();
    std::fs::write(
        &child,
        "---\ndefaults:\n  child: included\n---\n{{ child | default('missing') }}",
    )
    .unwrap();
    let request = request(dir.path());
    let standard = sc_composer::compose(&request).unwrap();
    std::fs::write(&root_template, "[[ TEMPLATE_NAME ]]\n@<child.md.j2>").unwrap();
    std::fs::write(
        &child,
        "---\ndefaults:\n  child: included\n---\n[[ child | default('missing') ]]",
    )
    .unwrap();
    let custom = compose_with_delimiters(&request, "[[", "]]", &mut NoopObserver).unwrap();
    assert_eq!(custom.variable_sources, standard.variable_sources);
    assert_eq!(custom.rendered_text, standard.rendered_text);
    assert_eq!(
        custom.variable_sources[&VariableName::new("TEMPLATE_NAME").unwrap()],
        VariableSource::Builtin
    );
    assert_eq!(
        custom.variable_sources[&VariableName::new("child").unwrap()],
        VariableSource::IncludedDefault
    );
}
