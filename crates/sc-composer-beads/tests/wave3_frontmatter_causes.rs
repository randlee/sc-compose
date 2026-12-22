//! Keep parser causes when Beads renders a formula.
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeRequest, BeadExecutionOptions, BeadOperation, BeadRenderBy,
    ExecuteInput, StdProcessRunner,
};
use std::collections::BTreeMap;

#[test]
fn malformed_frontmatter_keeps_reason_and_line_in_render_failure() {
    let root = tempfile::tempdir().unwrap();
    let template = root.path().join("bad.formula.toml.j2");
    let output = root.path().join("bad.formula.toml");
    std::fs::write(&template, "---\nrequired_variables: [\n---\nvalue = 1\n").unwrap();
    let request = BeadComposeRequest {
        schema: BEADS_SCHEMA_V1.into(),
        operation: BeadOperation::Render,
        working_directory: root.path().to_path_buf(),
        template,
        rendered_formula: output.clone(),
        compose_variables: serde_json::Map::new(),
        formula_name: None,
        bead_variables: BTreeMap::default(),
        bd_executable: None,
        pour_authorization: None,
        parent: None,
        ref_: None,
        expand_relation_rules: false,
        relations: Vec::new(),
        allowed_roots: Vec::new(),
    };
    let options = BeadExecutionOptions {
        render_by: BeadRenderBy::ScCompose,
        strict: false,
    };
    let outcome =
        sc_composer_beads::execute(ExecuteInput::new(&request, &options, &StdProcessRunner))
            .unwrap();
    assert!(matches!(
        outcome.receipt.outcome,
        sc_composer_beads::BeadOutcome::Failed { ref code } if code == "BEADS_RENDER_FAILED"
    ));
    let message = &outcome.receipt.stages[0].stderr_excerpt;
    assert!(message.contains("line"), "{message}");
    assert!(
        message.contains("expected") || message.contains("did not find"),
        "{message}"
    );
    assert!(!output.exists());
}

#[test]
fn render_failures_include_template_site_in_stage_excerpt() {
    let root = tempfile::tempdir().unwrap();
    let template = root.path().join("site.formula.toml.j2");
    let output = root.path().join("site.formula.toml");
    for text in [
        "value = \"{{{ missing }}}\"\n",
        "value = \"{{{ raise_exception('boom') }}}\"\n",
    ] {
        std::fs::write(&template, text).unwrap();
        let request = BeadComposeRequest {
            schema: BEADS_SCHEMA_V1.into(),
            operation: BeadOperation::Render,
            working_directory: root.path().to_path_buf(),
            template: template.clone(),
            rendered_formula: output.clone(),
            compose_variables: serde_json::Map::new(),
            formula_name: None,
            bead_variables: BTreeMap::new(),
            bd_executable: None,
            pour_authorization: None,
            parent: None,
            ref_: None,
            expand_relation_rules: false,
            relations: Vec::new(),
            allowed_roots: Vec::new(),
        };
        let options = BeadExecutionOptions {
            render_by: BeadRenderBy::ScCompose,
            strict: false,
        };
        let outcome =
            sc_composer_beads::execute(ExecuteInput::new(&request, &options, &StdProcessRunner))
                .unwrap();
        let excerpt = &outcome.receipt.stages[0].stderr_excerpt;
        assert!(excerpt.contains("site.formula.toml.j2:1"), "{excerpt}");
        assert_eq!(
            excerpt.matches("site.formula.toml.j2:1").count(),
            1,
            "{excerpt}"
        );
    }
}
