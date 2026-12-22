use std::collections::BTreeMap;
use std::path::PathBuf;

use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, TemplateInitPass, VariableName,
    init_workspace, lint_repository_templates, lint_request, parse_template_document,
    template_init,
};

fn request(root: &std::path::Path, template: &str) -> ComposeRequest {
    ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: PathBuf::from(template),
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
fn whitespace_control_raw_blocks_hide_literal_variables_from_lint() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("raw.json.j2");
    for source in [
        r#"{"literal":{%- raw %}"{{ literal }}"{% endraw %},"live":"{{ visible }}"}"#,
        r#"{"literal":{%+ raw %}"{{ literal }}"{% endraw %},"live":"{{ visible }}"}"#,
    ] {
        std::fs::write(&path, source).unwrap();
        let diagnostics = lint_request(&request(dir.path(), "raw.json.j2")).unwrap();
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            diagnostics[0].message.contains("visible"),
            "{diagnostics:?}"
        );
        assert!(
            !diagnostics[0].message.contains("literal"),
            "{diagnostics:?}"
        );
    }
}

#[test]
fn frontmatter_variable_names_that_look_like_yaml_values_remain_strings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("template.md.j2");
    std::fs::write(&path, "one two three").unwrap();
    let passes = [TemplateInitPass {
        pass_number: 1,
        variables: [("null", "one"), ("true", "two"), ("123", "three")]
            .into_iter()
            .map(|(name, value)| (VariableName::new(name).unwrap(), value.to_owned()))
            .collect(),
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
    let yaml = result
        .frontmatter_text
        .strip_prefix("---\n")
        .unwrap()
        .strip_suffix("---\n")
        .unwrap();
    let raw = sc_composer::var_file::parse_input_value_contents(yaml).unwrap();
    let raw_variables = raw["required_variables"].as_array().unwrap();
    for name in ["null", "true", "123"] {
        assert!(
            raw_variables
                .iter()
                .any(|value| value.as_str() == Some(name)),
            "{raw_variables:?}"
        );
    }
    let parsed = parse_template_document(&result.template_text).unwrap();
    let variables = parsed.frontmatter().unwrap().required_variables();
    assert_eq!(variables.len(), 3);
    for name in ["null", "true", "123"] {
        assert!(
            variables.iter().any(|value| value.as_str() == name),
            "{variables:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn write_reports_actual_bytes_for_a_device_target() {
    let dir = tempfile::tempdir().unwrap();
    let result = sc_composer::ComposeResult {
        rendered_text: "written bytes".to_owned(),
        resolve_result: sc_composer::ResolveResult {
            resolved_path: dir.path().join("text.txt.j2"),
            ..Default::default()
        },
        ..Default::default()
    };
    let written = sc_composer::write_composed(
        &result,
        Some(std::path::Path::new("/dev/null")),
        sc_composer::WriteOptions {
            dry_run: false,
            append: false,
        },
    )
    .unwrap();
    assert_eq!(written.bytes_written, Some(result.rendered_text.len()));
}

#[test]
fn init_keeps_repository_scope_while_lint_excludes_generated_directories() {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "root.json.j2",
        "nested/visible.json.j2",
        "reports/ignored.json.j2",
        ".sc/ignored.json.j2",
        "nested/.git/ignored.json.j2",
        "nested/target/ignored.json.j2",
    ] {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "{\"ready\": true}").unwrap();
    }
    let initialized = init_workspace(dir.path(), true).unwrap();
    let linted = lint_repository_templates(dir.path(), &[]).unwrap();
    let root = dir.path().canonicalize().unwrap();
    assert_eq!(
        initialized.scanned_templates,
        [
            ".sc/ignored.json.j2",
            "nested/.git/ignored.json.j2",
            "nested/target/ignored.json.j2",
            "nested/visible.json.j2",
            "reports/ignored.json.j2",
            "root.json.j2",
        ]
        .map(|path| root.join(path))
    );
    assert_eq!(linted.payload["data"]["templates_scanned"], 2);
}

#[cfg(unix)]
#[test]
fn initializer_reports_broken_template_symlinks_and_deduplicates_directory_cycles() {
    let root = tempfile::tempdir().unwrap();
    let broken = root.path().join("broken.json.j2");
    std::os::unix::fs::symlink("missing.json", &broken).unwrap();
    std::os::unix::fs::symlink(root.path(), root.path().join("cycle")).unwrap();
    let result = init_workspace(root.path(), true).unwrap();
    assert_eq!(result.scanned_templates.len(), 1);
    assert_eq!(
        result.scanned_templates[0].file_name().unwrap(),
        "broken.json.j2"
    );
    assert!(!result.validation_passed);
    assert!(!result.recommendations.is_empty());
    let lint = lint_repository_templates(root.path(), &[]).unwrap();
    assert_eq!(lint.payload["data"]["templates_scanned"], 0);
}

#[test]
fn initializer_discovers_only_case_insensitive_j2_templates() {
    let root = tempfile::tempdir().unwrap();
    for (index, suffix) in ["j2", "J2", "jinja", "jinja2"].into_iter().enumerate() {
        std::fs::write(
            root.path().join(format!("template-{index}.{suffix}")),
            "plain",
        )
        .unwrap();
    }
    let result = init_workspace(root.path(), true).unwrap();
    let names = result
        .scanned_templates
        .iter()
        .map(|path| path.file_name().unwrap().to_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(names, ["template-0.j2", "template-1.J2"]);
    assert!(result.validation_passed);
}
