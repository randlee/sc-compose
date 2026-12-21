use crate::support::sc_compose;

#[test]
fn unknown_argument_json_reports_the_usage_code() {
    let output = sc_compose().args(["render", "--bogus", "--json"]).run();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stderr.is_empty(), "{output:?}");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["diagnostics"][0]["code"], "ERR_USAGE");
    assert_eq!(value["diagnostics"][0]["schema"], "sc-error/1");
}

#[test]
fn unknown_argument_text_starts_with_the_usage_code() {
    let output = sc_compose().args(["render", "--bogus"]).run();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("ERR_USAGE: "));
}

#[test]
fn missing_separator_var_text_and_json() {
    for json in [false, true] {
        let mut invocation = sc_compose();
        invocation.args(["render", "--var", "bad"]);
        if json {
            invocation.arg("--json");
        }
        let output = invocation.run();
        assert_eq!(output.status.code(), Some(3));
        if json {
            assert!(output.stderr.is_empty());
            let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            let error = &value["diagnostics"][0];
            assert_eq!(error["code"], "ERR_ARGUMENT");
            assert_eq!(error["details"]["argument"]["given"], "bad");
        } else {
            assert!(output.stdout.is_empty());
            assert!(String::from_utf8_lossy(&output.stderr).starts_with("ERR_ARGUMENT: "));
        }
    }
}

#[test]
fn json_after_double_dash_prints_text() {
    let output = sc_compose()
        .args(["render", "--bogus", "--", "--json"])
        .run();
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("ERR_USAGE: "));
}
