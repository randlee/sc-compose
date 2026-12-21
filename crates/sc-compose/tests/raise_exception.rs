#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

fn location(diagnostic: &serde_json::Value) -> &serde_json::Value {
    if diagnostic["schema"] == "sc-error/1" {
        &diagnostic["details"]["location"]
    } else {
        diagnostic
    }
}

#[test]
fn raised_exception_has_location_for_render_and_checked_validation() {
    let root_fixture = temp_root("raised-exception");
    let root = root_fixture.canonicalize().unwrap();
    write_file(&root.join("main.md.j2"), "before\n@<child.md.j2>\n");
    write_file(
        &root.join("child.md.j2"),
        "child\n{{ raise_exception('halt here') }}\n",
    );
    for command in ["render", "validate"] {
        let mut cli = sc_compose();
        cli.args([command, "--mode", "file", "--root"])
            .arg(&root)
            .args(["--file", "main.md.j2", "--strict", "--json"]);
        if command == "validate" {
            cli.arg("--check-render");
        }
        let output = cli.run();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let diagnostic = json["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["code"] == "ERR_RENDER_RAISED")
            .unwrap_or_else(|| panic!("{json}"));
        assert!(
            diagnostic["message"]
                .as_str()
                .unwrap()
                .contains("halt here"),
            "{json}"
        );
        assert_eq!(
            location(diagnostic)["path"],
            root.join("child.md.j2").display().to_string()
        );
        assert_eq!(location(diagnostic)["line"], 2);
        assert!(
            !json["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "ERR_VAL_UNDECLARED_TOKEN"),
            "{json}"
        );
    }
}

#[test]
fn bare_raise_exception_is_undefined_and_strictly_undeclared() {
    let root = temp_root("bare-raise");
    write_file(&root.join("bare.j2"), "{{ raise_exception }}\n");
    for strict in [false, true] {
        let mut command = sc_compose();
        command
            .args(["render", "--root"])
            .arg(&root)
            .args(["--file", "bare.j2", "--json"]);
        if strict {
            command.arg("--strict");
        }
        let output = command.run();
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        if strict {
            assert_eq!(output.status.code(), Some(2), "{json}");
            assert!(
                json["diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|d| d["code"] == "ERR_VAL_UNDECLARED_TOKEN"),
                "{json}"
            );
        } else {
            assert!(output.status.success(), "{json}");
            assert_eq!(json["payload"]["body"], "");
        }
        assert!(
            !String::from_utf8_lossy(&output.stdout)
                .contains("sc_composer::renderer::raise_exception")
        );
    }
}

#[test]
fn strict_raise_exception_call_ignores_identifier_suffix_occurrence() {
    let root = temp_root("raise-call-identifier-suffix");
    write_file(
        &root.join("call.j2"),
        "---\nrequired_variables:\n  - obj.raise_exception\ndefaults:\n  my_raise_exception: false\n  raise_exception_flag: false\n  obj:\n    raise_exception: false\n---\n{{ raise_exception('bad') if my_raise_exception or raise_exception_flag or obj.raise_exception else 'ok' }}\n",
    );

    let output = sc_compose()
        .args(["render", "--root"])
        .arg(&root)
        .args(["--file", "call.j2", "--strict", "--json"])
        .run();

    assert!(output.status.success(), "{output:?}");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["payload"]["body"], "ok", "{json}");
    assert!(
        !json["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|diagnostic| diagnostic["code"] == "ERR_VAL_UNDECLARED_TOKEN"),
        "{json}"
    );
}

#[test]
fn later_pass_path_is_present_without_all_and_for_checked_validate() {
    let root_fixture = temp_root("pass-raise-all-entrypoints");
    let root = root_fixture.canonicalize().unwrap();
    write_file(
        &root.join("multi.j2"),
        "---\npass: 1\n---\n---\npass: 2\n---\nx\n{{{ raise_exception('pass2') }}}\n",
    );
    for command in ["render", "validate"] {
        let mut cli = sc_compose();
        cli.args([command, "--root"])
            .arg(&root)
            .args(["--file", "multi.j2", "--json"]);
        if command == "validate" {
            cli.arg("--check-render");
        }
        let output = cli.run();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let diagnostic = json["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["code"] == "ERR_RENDER_RAISED")
            .unwrap_or_else(|| panic!("{json}"));
        assert_eq!(
            location(diagnostic)["path"],
            root.join("multi.j2").display().to_string(),
            "{json}"
        );
        assert!(location(diagnostic)["line"].is_null());
        assert!(location(diagnostic)["column"].is_null());
    }
}

#[test]
fn later_pass_raise_exception_json_includes_pass_location() {
    let root_fixture = temp_root("pass-raise");
    let root = root_fixture.canonicalize().unwrap();
    write_file(
        &root.join("multi.j2"),
        "---\npass: 1\n---\n---\npass: 2\n---\nx\n{{{ raise_exception('pass2') }}}\n",
    );
    let output = sc_compose()
        .args(["render", "--root"])
        .arg(&root)
        .args([
            "--file", "multi.j2", "--all", "--pass", "1", "--pass", "2", "--json",
        ])
        .run();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostic = json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "ERR_RENDER_RAISED")
        .unwrap();
    assert_eq!(
        location(diagnostic)["path"],
        root.join("multi.j2").display().to_string()
    );
    assert!(location(diagnostic)["line"].is_null());
    assert!(location(diagnostic)["column"].is_null());
    // The verbatim document preserves engine and native causes; human rendering skips the engine copy.
    assert_eq!(
        diagnostic["cause"],
        serde_json::json!([
            {"message":"invalid operation: pass2 (in multi.j2:2 of the pass 2 input)"},
            {"message":"template raised an exception"}
        ])
    );
    let text = sc_compose()
        .args(["render", "--root"])
        .arg(&root)
        .args(["--file", "multi.j2", "--all", "--pass", "1", "--pass", "2"])
        .run();
    let stderr = String::from_utf8_lossy(&text.stderr);
    assert!(stderr.contains(":2 of the pass 2 input)"), "{stderr}");
}
