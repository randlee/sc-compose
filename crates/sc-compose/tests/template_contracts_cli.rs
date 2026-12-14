mod support;

use support::{TempFixture, parse_stdout, sc_compose, write_file};

#[test]
fn lint_without_target_runs_repository_sweep() {
    let fixture = TempFixture::new("repository-template-lint");
    write_file(
        &fixture.path.join("templates/clean.json.j2"),
        "{\"value\": {{ value | tojson }} }\n",
    );
    write_file(
        &fixture.path.join("nested/invalid.json.j2"),
        "{\"value\": \"{{ value }}\"}\n",
    );

    let output = sc_compose()
        .args([
            "lint",
            "--root",
            fixture.path.to_str().expect("UTF-8 fixture root"),
            "--json",
        ])
        .output()
        .expect("run repository template lint");

    assert_eq!(output.status.code(), Some(2));
    let envelope = parse_stdout(&output);
    let payload = &envelope["payload"];
    assert_eq!(payload["command_id"], "template-contracts");
    assert_eq!(payload["target"], "template-contracts");
    assert_eq!(payload["outcome"], "failed");
    assert_eq!(payload["exit_status"], 2);
    assert_eq!(payload["raw_payload"]["command"], "template-contracts");
    assert_eq!(payload["raw_payload"]["data"]["templates_scanned"], 2);
    assert!(
        payload["findings_count"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );
    assert!(
        fixture
            .path
            .join("reports/latest/sc-lint/index.html")
            .is_file()
    );
    assert!(
        fixture
            .path
            .join("reports/latest/sc-lint/raw/template-contracts.json")
            .is_file()
    );
}

#[test]
fn lint_rejects_removed_target_argument() {
    let output = sc_compose()
        .args(["lint", "--target", "template-contracts", "--json"])
        .output()
        .expect("run lint with removed target argument");

    assert_eq!(output.status.code(), Some(3));
    let envelope = parse_stdout(&output);
    assert_eq!(envelope["diagnostics"][0]["code"], "ERR_CONFIG_PARSE");
    assert!(
        envelope["diagnostics"][0]["message"]
            .as_str()
            .is_some_and(|message| message.contains("unexpected argument '--target'"))
    );
}

#[test]
fn validate_lint_auto_mode_quoted_placeholder_is_nonzero_with_location() {
    let fixture = TempFixture::new("template-contracts-validate");
    write_file(
        &fixture.path.join("payload.json.j2"),
        "{\"value\": \"{{ value }}\"}\n",
    );
    let output = sc_compose()
        .args([
            "validate",
            "--lint",
            "--mode",
            "file",
            "--root",
            fixture.path.to_str().expect("UTF-8 fixture root"),
            "--file",
            "payload.json.j2",
            "--var",
            "value=hello",
            "--json",
        ])
        .output()
        .expect("run validate --lint");

    assert_eq!(output.status.code(), Some(2));
    let envelope = parse_stdout(&output);
    assert_eq!(envelope["payload"]["valid"], true);
    let diagnostic = envelope["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .find(|diagnostic| {
            diagnostic["code"] == "ERR_JSON_MODE_CONTRACT" && diagnostic["severity"] == "error"
        })
        .expect("quoted placeholder diagnostic");
    assert_eq!(diagnostic["severity"], "error");
    assert_eq!(diagnostic["line"], 1);
    assert_eq!(diagnostic["column"], 12);
}
