//! Keep parser causes when Beads renders a formula.
#[test]
fn malformed_frontmatter_keeps_reason_and_line_in_render_failure() {
    let root = tempfile::tempdir().unwrap();
    let template = root.path().join("bad.formula.toml.j2");
    let output = root.path().join("bad.formula.toml");
    std::fs::write(&template, "---\nrequired_variables: [\n---\nvalue = 1\n").unwrap();
    let error =
        sc_composer_beads::render::render_formula(&template, &output, &serde_json::Map::new())
            .unwrap_err();
    assert_eq!(error.code(), "BEADS_RENDER_FAILED");
    let message = error.to_string();
    assert!(message.contains("line"), "{message}");
    assert!(
        message.contains("expected") || message.contains("did not find"),
        "{message}"
    );
    assert!(!output.exists());
}
