use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, Diagnostic, DiagnosticCode,
    DiagnosticSeverity, NoopObserver, ProfileKind, ProfileName, RenderCheckReport,
    TemplateContractsOutcome, VariableName, apply_builtin_overrides, checked_validate,
    derived_output_path, lint_repository_templates, lint_request, planned_init_changes,
};

fn root(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "sc-library-planning-{label}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path.canonicalize().unwrap()
}

fn request(root: &Path, name: &str, source: &str) -> ComposeRequest {
    std::fs::write(root.join(name), source).unwrap();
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
fn checked_validation_classifies_all_outcomes_and_retains_supplied_diagnostics() {
    let root = root("checked");
    for (name, source, expected) in [
        (
            "valid.json.j2",
            "{\"value\": {{ value }}}",
            "render_checked",
        ),
        ("invalid.json.j2", "not-json", "render_invalid"),
        (
            "missing.json.j2",
            "---\nrequired_variables: [missing]\n---\n{{ missing }}",
            "context_required",
        ),
        (
            "contract.json.j2",
            "{{ value | nonexistent_filter }}",
            "contract_invalid",
        ),
    ] {
        let mut request = request(&root, name, source);
        request
            .vars_input
            .insert(VariableName::new("value").unwrap(), serde_json::json!(1));
        let supplied = Diagnostic::new(
            DiagnosticSeverity::Warning,
            DiagnosticCode::WarnLintRedundantFilterChain,
            "caller diagnostic",
        );
        let report = checked_validate(
            &request,
            &root.join(name),
            &mut NoopObserver,
            vec![supplied.clone()],
        );
        assert_eq!(report.diagnostics()[0], supplied);
        assert_eq!(serde_json::to_value(&report).unwrap()["state"], expected);
        assert_eq!(report.permits_emission(), expected == "render_checked");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn repository_lint_uses_request_analyzer_and_keeps_warnings_nonfatal() {
    let root = root("lint");
    let request = request(&root, "auto.json.j2", "{\"value\": \"{{ value }}\"}");
    let diagnostics = lint_request(&request).unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, DiagnosticCode::ErrJsonModeContract);
    assert_eq!(
        diagnostics[0].path.as_ref().unwrap(),
        &root.join("auto.json.j2")
    );
    assert_eq!(diagnostics[0].line, Some(1));
    std::fs::write(
        root.join("legacy.json.j2"),
        "---\njson_escape_mode: legacy\n---\n{\"value\": \"{{ value }}\"}",
    )
    .unwrap();
    let report = lint_repository_templates(&root, &[]).unwrap();
    assert_eq!(report.outcome, TemplateContractsOutcome::Failed);
    assert_eq!(report.payload["data"]["templates_scanned"], 2);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&report.raw_json).unwrap(),
        report.payload
    );
    std::fs::write(root.join("auto.json.j2"), "{\"value\": {{ value }}}").unwrap();
    let report = lint_repository_templates(&root, &[]).unwrap();
    assert_eq!(report.outcome, TemplateContractsOutcome::Passed);
    assert_eq!(report.payload["ok"], true);
    assert!(!report.payload["diagnostics"].as_array().unwrap().is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn builtin_overrides_output_paths_and_init_planning_are_callable_without_cli_state() {
    let root = root("planning");
    let mut request = request(&root, "note.md.j2", "text");
    apply_builtin_overrides(
        &mut request,
        &[("HOSTNAME".to_owned(), "provided".to_owned())],
    )
    .unwrap();
    assert_eq!(
        request.vars_input[&VariableName::new("HOSTNAME").unwrap()],
        "provided"
    );
    let error = apply_builtin_overrides(&mut request, &[("OTHER".to_owned(), "no".to_owned())])
        .unwrap_err();
    assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
    let error: sc_composer::ComposeError = error.into();
    assert_eq!(error.diagnostics()[0].code, DiagnosticCode::ErrConfigParse);
    assert_eq!(
        derived_output_path(&request, None, "unused"),
        PathBuf::from("note.md")
    );
    let explicit = root.join("outside-output.txt");
    assert_eq!(
        derived_output_path(&request, Some(&explicit), "unused"),
        explicit
    );
    request.mode = ComposeMode::Profile {
        kind: ProfileKind::Agent,
        name: ProfileName::new("demo").unwrap(),
    };
    assert_eq!(
        derived_output_path(&request, None, "01ARZ3NDEKTSV4RRFFQ69G5FAV"),
        root.join(".prompts/demo-01ARZ3NDEKTSV4RRFFQ69G5FAV.md")
    );
    assert_eq!(
        planned_init_changes(&root).unwrap(),
        vec![root.join(".prompts"), root.join(".gitignore")]
    );
    assert!(!root.join(".prompts").exists());
    std::fs::create_dir(root.join(".prompts")).unwrap();
    std::fs::write(root.join(".gitignore"), "other\n.prompts/\n").unwrap();
    assert!(planned_init_changes(&root).unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join(".gitignore")).unwrap(),
        "other\n.prompts/\n"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[derive(Default)]
struct Events(Vec<&'static str>);
impl sc_composer::CompositionObserver for Events {
    fn on_resolve_attempt(&mut self, _: &sc_composer::ResolveAttemptEvent) {
        self.0.push("attempt");
    }
    fn on_resolve_outcome(&mut self, _: &sc_composer::ResolveOutcomeEvent) {
        self.0.push("resolved");
    }
    fn on_include_outcome(&mut self, _: &sc_composer::IncludeOutcomeEvent) {
        self.0.push("included");
    }
    fn on_validation_outcome(&mut self, _: &sc_composer::ValidationOutcomeEvent) {
        self.0.push("validated");
    }
    fn on_render_outcome(&mut self, _: &sc_composer::RenderOutcomeEvent) {
        self.0.push("rendered");
    }
}

#[test]
fn checked_validation_retains_the_two_existing_operation_callback_sequences() {
    let root = root("events");
    let request = request(&root, "template.json.j2", "{\"ok\":true}");
    let mut events = Events::default();
    let static_report = sc_composer::validate_with_observer(&request, &mut events).unwrap();
    let checked = checked_validate(
        &request,
        &static_report.resolve_result.resolved_path,
        &mut events,
        Vec::new(),
    );
    assert!(matches!(checked, RenderCheckReport::RenderChecked { .. }));
    assert_eq!(
        events.0,
        [
            "attempt",
            "resolved",
            "included",
            "validated",
            "attempt",
            "resolved",
            "included",
            "validated",
            "rendered"
        ]
    );
    std::fs::remove_dir_all(root).unwrap();
}
