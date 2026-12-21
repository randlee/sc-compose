use sc_composer_beads::parse_request;
use std::error::Error;

#[test]
fn failed_path_canonicalization_preserves_io_source() {
    let root = tempfile::tempdir().unwrap();
    let parent = root.path().join("not-a-directory");
    std::fs::write(&parent, "file").unwrap();
    let template = root.path().join("template.formula.toml.j2");
    std::fs::write(&template, "formula = 'x'\n").unwrap();
    let json = serde_json::json!({
        "schema": "sc-compose/beads/v1",
        "operation": "render",
        "working_directory": root.path(),
        "template": template,
        "rendered_formula": "out.formula.toml",
        "compose_variables": {},
        "bead_variables": {}
    });
    let request = parse_request(&json.to_string()).unwrap();
    for field in ["working_directory", "template", "allowed_root"] {
        let mut request = request.clone();
        let invalid = parent.join("child");
        let expected_kind = std::fs::canonicalize(&invalid).unwrap_err().kind();
        match field {
            "working_directory" => request.working_directory = invalid,
            "template" => request.template = invalid,
            _ => request.allowed_roots.push(invalid),
        }
        let error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &request,
            &sc_composer_beads::BeadExecutionOptions::default(),
            &sc_composer_beads::StdProcessRunner,
        ))
        .map(|outcome| outcome.receipt)
        .unwrap_err();
        assert_eq!(
            sc_composer_beads::error_code(&error),
            "BEADS_TEMPLATE_PATH_INVALID",
            "{field}"
        );
        let wire = serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap();
        assert_eq!(
            wire.as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            [
                "cause", "class", "code", "details", "hints", "message", "schema", "severity"
            ]
        );
        assert_eq!(wire["details"]["stage"], "request");
        assert!(
            wire["hints"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .is_string()
        );
        let source = error.source().expect("filesystem cause is retained");
        assert_eq!(
            source.downcast_ref::<std::io::Error>().unwrap().kind(),
            expected_kind,
            "{field}"
        );
    }
}

#[test]
fn missing_working_directory_preserves_the_io_cause() {
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("missing-workspace");
    let json = serde_json::json!({
        "schema": "sc-compose/beads/v1", "operation": "render",
        "working_directory": missing, "template": "sample.formula.toml.j2",
        "rendered_formula": "sample.formula.toml", "compose_variables": {}, "bead_variables": {}
    });
    let request = parse_request(&json.to_string()).unwrap();
    let error = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &request,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &sc_composer_beads::StdProcessRunner,
    ))
    .map(|outcome| outcome.receipt)
    .unwrap_err();
    assert_eq!(
        sc_composer_beads::error_code(&error),
        "BEADS_TEMPLATE_PATH_INVALID"
    );
    let source = error.source().expect("missing workspace retains I/O cause");
    assert_eq!(
        source.downcast_ref::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
}
