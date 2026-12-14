//! Named lint findings share the repository migration projection.
use sc_composer::{
    ComposePolicy, ConfiningRoot, JsonEscapeMode, lint_repository_templates, lint_templates,
};

#[test]
fn named_findings_match_repository_mode_and_migration() {
    for mode in ["auto", "legacy"] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("input.json.j2");
        std::fs::write(
            &path,
            format!("---\njson_escape_mode: {mode}\n---\n{{\"value\": \"{{{{ value }}}}\"}}\n"),
        )
        .unwrap();
        let root = ConfiningRoot::new(directory.path()).unwrap();
        let report = lint_templates(&[path], &root, &ComposePolicy::default()).unwrap();
        let named = serde_json::to_value(&report).unwrap();
        let findings = named["findings"]
            .as_array()
            .expect("named findings are present");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["mode"], mode);
        assert!(
            findings[0]["migration_recommendation"]
                .as_str()
                .unwrap()
                .contains("migration")
        );
        let repository = lint_repository_templates(directory.path(), &[]).unwrap();
        assert_eq!(named["findings"], repository.payload["data"]["findings"]);
        assert_eq!(
            findings[0]["diagnostic"],
            serde_json::to_value(&report.diagnostics[0]).unwrap()
        );
        assert!(findings[0]["diagnostic"].get("mode").is_none());
    }
}

#[test]
fn named_finding_mode_uses_caller_override() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("input.json.j2");
    std::fs::write(
        &path,
        "---\njson_escape_mode: legacy\n---\n{\"value\": \"{{ value }}\"}",
    )
    .unwrap();
    let root = ConfiningRoot::new(directory.path()).unwrap();
    let policy = ComposePolicy {
        json_escape_mode: Some(JsonEscapeMode::Auto),
        ..ComposePolicy::default()
    };
    let named = serde_json::to_value(lint_templates(&[path], &root, &policy).unwrap()).unwrap();
    assert_eq!(named["findings"][0]["mode"], "auto");
    assert_eq!(
        named["findings"][0]["diagnostic_code"],
        "ERR_JSON_MODE_CONTRACT"
    );
    assert_eq!(named["valid"], false);
}
