mod support;

use support::{TempFixture, parse_stdout, write_file};

#[test]
fn validate_lint_auto_mode_quoted_placeholder_is_nonzero_with_location() {
    let fixture = TempFixture::new("template-contracts-validate");
    write_file(
        &fixture.path.join("payload.json.j2"),
        "{\"value\": \"{{ value }}\"}\n",
    );
    let output = crate::support::ScComposeCommand::validate_file(
        fixture.path.to_str().expect("UTF-8 fixture root"),
        "payload.json.j2",
    )
    .arg("--lint")
    .arg("--var")
    .arg("value=hello")
    .arg("--json")
    .run();

    assert_eq!(output.status.code(), Some(2));
    let envelope = parse_stdout(&output);
    assert_eq!(envelope["payload"]["valid"], false);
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
