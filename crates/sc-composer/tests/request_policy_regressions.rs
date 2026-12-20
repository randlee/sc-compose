//! Request policy and source snapshot regressions.
use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, CompositionObserver, ConfiningRoot,
    IncludeOutcomeEvent, JsonEscapeMode, compose, compose_with_observer, frontmatter_init,
    lint_request,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn request(root: &Path, name: &str, text: &str) -> ComposeRequest {
    fs::write(root.join(name), text).unwrap();
    ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: name.into(),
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
fn lint_honors_caller_mode_without_frontmatter() {
    let root = tempfile::tempdir().unwrap();
    let mut request = request(root.path(), "main.json.j2", "{\"value\":\"{{ value }}\"}");
    request.policy.json_escape_mode = Some(JsonEscapeMode::Legacy);
    assert!(
        !lint_request(&request)
            .unwrap()
            .iter()
            .any(|d| d.code == sc_composer::codes::ERR_JSON_MODE_CONTRACT)
    );
}
#[test]
fn force_unchanged_frontmatter_reports_no_change() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("main.j2");
    fs::write(&path, "hello {{ name }}\n").unwrap();
    frontmatter_init(&path, false, false).unwrap();
    let before = fs::read(&path).unwrap();
    let result = frontmatter_init(&path, true, false).unwrap();
    assert!(!result.would_change);
    assert!(!result.changed);
    assert_eq!(fs::read(&path).unwrap(), before);
}
#[test]
fn all_single_pass_warning_is_library_policy() {
    let root = tempfile::tempdir().unwrap();
    let request = request(root.path(), "main.j2", "hello");
    assert!(
        sc_composer::compose_multi_pass(
            &request,
            &sc_composer::MultiPassPolicy(
                request
                    .policy
                    .passes
                    .iter()
                    .map(|pass| (Some(u32::from(pass.pass_number)), pass.clone()))
                    .collect()
            ),
            &mut sc_composer::NoopObserver
        )
        .unwrap()
        .warnings
        .iter()
        .any(|d| d.code == sc_composer::codes::WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK)
    );
    assert!(
        sc_composer::validate_multi_pass(
            &request,
            &sc_composer::MultiPassPolicy(
                request
                    .policy
                    .passes
                    .iter()
                    .map(|pass| (Some(u32::from(pass.pass_number)), pass.clone()))
                    .collect()
            ),
            &mut sc_composer::NoopObserver
        )
        .unwrap()
        .warnings
        .iter()
        .any(|d| d.code == sc_composer::codes::WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK)
    );
}
#[test]
fn all_render_checks_group_count_but_validation_does_not() {
    let root = tempfile::tempdir().unwrap();
    let request = request(
        root.path(),
        "main.j2",
        "---\npass: 2\n---\n---\npass: 1\n---\nhello\n",
    );
    compose(&request).expect("without all the existing inferred pass contexts are valid");
    sc_composer::validate_multi_pass(
        &request,
        &sc_composer::MultiPassPolicy(
            request
                .policy
                .passes
                .iter()
                .map(|pass| (Some(u32::from(pass.pass_number)), pass.clone()))
                .collect(),
        ),
        &mut sc_composer::NoopObserver,
    )
    .unwrap();
    let error = sc_composer::compose_multi_pass(
        &request,
        &sc_composer::MultiPassPolicy(
            request
                .policy
                .passes
                .iter()
                .map(|pass| (Some(u32::from(pass.pass_number)), pass.clone()))
                .collect(),
        ),
        &mut sc_composer::NoopObserver,
    )
    .expect_err("two headers require two input groups");
    assert!(
        sc_composer::diagnostics(&error)
            .iter()
            .any(|d| d.code == sc_composer::codes::ERR_CONFIG_PARSE)
    );
}
struct RemoveIncluded(PathBuf);
impl CompositionObserver for RemoveIncluded {
    fn on_include_outcome(&mut self, _: &IncludeOutcomeEvent) {
        fs::remove_file(&self.0).unwrap();
    }
}
#[test]
fn render_error_uses_expansion_snapshot_after_include_removed() {
    let root = tempfile::tempdir().unwrap();
    let request = request(root.path(), "main.j2", "root\n@<child.j2>\n");
    let child = root.path().join("child.j2");
    fs::write(&child, "first\n{{ value | no_such_filter }}\n").unwrap();
    let child = child.canonicalize().unwrap();
    let error = compose_with_observer(&request, &mut RemoveIncluded(child.clone())).unwrap_err();
    assert!(
        sc_composer::diagnostics(&error)
            .iter()
            .any(|d| d.path.as_deref() == Some(child.as_path()) && d.line == Some(2)),
        "{error:?}"
    );
}
#[cfg(unix)]
#[test]
fn literal_init_has_same_parent_confinement_as_frontmatter_init() {
    use sc_composer::{TemplateInitOptions, TemplateInitPass, template_init};
    let root = tempfile::tempdir().unwrap();
    let inside = root.path().join("inside");
    fs::create_dir(&inside).unwrap();
    let outside = root.path().join("outside.j2");
    fs::write(&outside, "literal").unwrap();
    let link = inside.join("link.j2");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    let frontmatter_error = frontmatter_init(&link, false, true).unwrap_err();
    assert_eq!(
        frontmatter_error.code(),
        Some(sc_composer::codes::ERR_RESOLVE_ESCAPE)
    );
    let passes = [TemplateInitPass::try_new(1, [("name".into(), "literal".into())]).unwrap()];
    let error = template_init(
        &link,
        &passes,
        TemplateInitOptions {
            force: false,
            dry_run: true,
        },
    )
    .expect_err("linked target escapes its parent");
    assert!(
        sc_composer::diagnostics(&error)
            .iter()
            .any(|d| d.code == sc_composer::codes::ERR_RESOLVE_ESCAPE)
    );
    assert_eq!(fs::read_to_string(outside).unwrap(), "literal");
}

#[test]
fn custom_render_error_keeps_removed_include_origin() {
    let root = tempfile::tempdir().unwrap();
    let request = request(root.path(), "main.j2", "root\n@<child.j2>\n");
    let child = root.path().join("child.j2");
    fs::write(&child, "first\n[[ value | no_such_filter ]]\n").unwrap();
    let child = child.canonicalize().unwrap();
    let error = sc_composer::compose_with_delimiters(
        &request,
        "[[",
        "]]",
        &mut RemoveIncluded(child.clone()),
    )
    .unwrap_err();
    assert!(
        sc_composer::diagnostics(&error)
            .iter()
            .any(|d| d.path.as_deref() == Some(child.as_path()) && d.line == Some(2)),
        "{error:?}"
    );
}

#[test]
fn legacy_policy_struct_literal_and_wire_shape_are_unchanged() {
    let policy = ComposePolicy {
        strict_undeclared_variables: false,
        unknown_variable_policy: sc_composer::UnknownVariablePolicy::Ignore,
        unbound_variable_policy: None,
        max_include_depth: sc_composer::IncludeDepth::new(32),
        allowed_roots: Vec::new(),
        resolver_policy: sc_composer::ResolverPolicy::default(),
        passes: Vec::new(),
        json_escape_mode: None,
    };
    assert!(
        !serde_json::to_value(&policy)
            .unwrap()
            .as_object()
            .unwrap()
            .contains_key("multi_pass")
    );
    let root = tempfile::tempdir().unwrap();
    let request = request(root.path(), "main.j2", "hello");
    assert!(compose(&request).unwrap().warnings.is_empty());
}

#[test]
fn all_with_matching_groups_renders_stacked_headers() {
    let root = tempfile::tempdir().unwrap();
    let mut request = request(
        root.path(),
        "main.j2",
        "---\npass: 2\n---\n---\npass: 1\n---\nhello\n",
    );
    request.policy.passes = vec![
        sc_composer::PassConfig {
            pass_number: 2,
            ..Default::default()
        },
        sc_composer::PassConfig {
            pass_number: 1,
            ..Default::default()
        },
    ];
    let result = sc_composer::compose_multi_pass(
        &request,
        &sc_composer::MultiPassPolicy(
            request
                .policy
                .passes
                .iter()
                .map(|pass| (Some(u32::from(pass.pass_number)), pass.clone()))
                .collect(),
        ),
        &mut sc_composer::NoopObserver,
    )
    .unwrap();
    assert_eq!(result.rendered_text, "hello");
    assert!(
        !result
            .warnings
            .iter()
            .any(|d| d.code == sc_composer::codes::WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK)
    );
}

#[test]
fn ordered_policy_inputs_are_bound_by_the_library() {
    let root = tempfile::tempdir().unwrap();
    let request = request(
        root.path(),
        "main.j2",
        "---\npass: 2\n---\n---\npass: 1\n---\n{{{ value }}}/{{ value }}",
    );
    let value = sc_composer::VariableName::new("value").unwrap();
    let policy = sc_composer::MultiPassPolicy(vec![
        (
            None,
            sc_composer::PassConfig {
                defaults: BTreeMap::from([(value.clone(), serde_json::json!("first"))]),
                ..Default::default()
            },
        ),
        (
            None,
            sc_composer::PassConfig {
                defaults: BTreeMap::from([(value, serde_json::json!("second"))]),
                ..Default::default()
            },
        ),
    ]);
    let result =
        sc_composer::compose_multi_pass(&request, &policy, &mut sc_composer::NoopObserver).unwrap();
    assert_eq!(result.rendered_text, "first/second");
    assert!(request.policy.passes.is_empty());
    assert!(request.vars_input.is_empty());
}
