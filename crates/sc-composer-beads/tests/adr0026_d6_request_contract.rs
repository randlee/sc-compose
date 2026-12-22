use std::fs;

use sc_composer_beads::{BeadOperation, StdProcessRunner, parse_request};
use serde_json::json;

#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
use fs_fixture::{temp_root, write_file};

#[test]
fn unknown_top_level_annotations_are_ignored_for_every_operation() {
    for operation in [
        BeadOperation::Render,
        BeadOperation::Validate,
        BeadOperation::PreviewPour,
        BeadOperation::Pour,
        BeadOperation::PreviewAttach,
        BeadOperation::Attach,
    ] {
        let request = json!({
            "schema": "sc-compose/beads/v1",
            "operation": operation,
            "working_directory": "/work",
            "template": "caller-selected-template.source",
            "rendered_formula": "/work/formula.toml",
            "compose_variables": {},
            "bead_variables": {},
            "caller_annotation": {"owner": "another-tool"}
        });

        let parsed = parse_request(&request.to_string()).unwrap_or_else(|error| {
            panic!("{operation:?} rejected an unknown annotation: {error}")
        });
        assert_eq!(parsed.operation, operation);
        assert_eq!(
            parsed.template,
            std::path::PathBuf::from("caller-selected-template.source")
        );
    }
}

#[test]
fn request_template_suffix_is_not_enforced_when_rendered_extension_is_supported() {
    let root = temp_root("template-suffix");
    let template = root.join("caller-template.source");
    let rendered_formula = root.join("result.formula.toml");
    write_file(&template, "title = \"suffix is caller-owned\"\n");
    let request = json!({
        "schema": "sc-compose/beads/v1",
        "operation": "render",
        "working_directory": root.to_path_buf(),
        "template": template,
        "rendered_formula": rendered_formula,
        "compose_variables": {},
        "bead_variables": {},
        "caller_annotation": "preserved by the caller"
    });
    let parsed =
        parse_request(&request.to_string()).expect("request with unconventional template suffix");

    let receipt = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
        &parsed,
        &sc_composer_beads::BeadExecutionOptions::default(),
        &StdProcessRunner,
    ))
    .map(|outcome| outcome.receipt)
    .expect("render with a caller-selected template suffix");

    assert_eq!(receipt.outcome, sc_composer_beads::BeadOutcome::Succeeded);
    assert_eq!(
        fs::read_to_string(rendered_formula).expect("rendered formula"),
        "title = \"suffix is caller-owned\""
    );
}

#[test]
fn request_json_refuses_out_of_range_integer_without_rounding() {
    let request = |value: &str| {
        format!(
            r#"{{"schema":"sc-compose/beads/v1","operation":"render","working_directory":".","template":"a.j2","rendered_formula":"a.toml","compose_variables":{{"n":{value}}},"bead_variables":{{}}}}"#
        )
    };
    let error = parse_request(&request("1180591620717411303424")).unwrap_err();
    assert_eq!(
        error.code(),
        sc_composer_beads::codes::BEADS_REQUEST_DESERIALIZATION_FAILED
    );
    assert!(
        error.message().contains("1180591620717411303424"),
        "{error}"
    );
    for value in ["18446744073709551615", "1e30"] {
        assert!(parse_request(&request(value)).is_ok(), "{value}");
    }
}

#[test]
fn render_request_bad_ref_reports_graph_id_field() {
    let request = r#"{"schema":"sc-compose/beads/v1","operation":"render","working_directory":".","template":"a.j2","rendered_formula":"a.toml","compose_variables":{},"bead_variables":{},"ref":"bad ref"}"#;
    let error = parse_request(request).unwrap_err();
    assert_eq!(
        error.code(),
        sc_composer_beads::codes::BEADS_GRAPH_ID_INVALID
    );
    let doc: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(doc["details"]["field"], "ref");
}
