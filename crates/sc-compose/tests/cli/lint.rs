use crate::support::{TempFixture, parse_stdout, sc_compose, write_file};

#[test]
fn lint_named_template_reports_same_findings_as_validate_lint() {
    let fixture = TempFixture::new("named-template-lint");
    write_file(
        &fixture.path.join("payload.json.j2"),
        "{\"value\": \"{{ value }}\"}\n",
    );
    let root = fixture.path.to_str().expect("UTF-8 fixture root");

    let lint = sc_compose()
        .args(["lint", "payload.json.j2", "--root", root, "--json"])
        .run();
    let validate = crate::support::ScComposeCommand::validate_file(root, "payload.json.j2")
        .arg("--lint")
        .arg("--json")
        .run();

    assert_eq!(lint.status.code(), Some(2));
    assert_eq!(validate.status.code(), Some(2));
    let lint = parse_stdout(&lint);
    let validate = parse_stdout(&validate);
    let lint_diagnostics = &lint["diagnostics"];
    let validate_findings = validate["diagnostics"]
        .as_array()
        .expect("validate diagnostics")
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "ERR_JSON_MODE_CONTRACT")
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        lint_diagnostics.as_array().expect("lint diagnostics"),
        &validate_findings
    );
    assert_eq!(lint["payload"]["valid"], false);
}

#[test]
fn lint_without_template_runs_repository_sweep() {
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
        .run();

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
fn repository_sweep_reports_auto_and_legacy_contract_findings() {
    let fixture = TempFixture::new("repository-lint-contract-findings");
    write_file(
        &fixture.path.join("auto.json.j2"),
        "{\"value\": \"{{ value }}\"}\n",
    );
    write_file(
        &fixture.path.join("legacy.json.j2"),
        "---\njson_escape_mode: legacy\n---\n{\"value\": \"{{ value }}\"}\n",
    );
    let output = sc_compose()
        .args(["lint", "--root"])
        .arg(&fixture.path)
        .arg("--json")
        .run();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let envelope = parse_stdout(&output);
    let findings = envelope["payload"]["raw_payload"]["data"]["findings"]
        .as_array()
        .unwrap();
    assert!(findings.iter().any(|finding| finding["mode"] == "auto"
        && finding["diagnostic_code"] == "ERR_JSON_MODE_CONTRACT"));
    let legacy = findings
        .iter()
        .find(|finding| {
            finding["mode"] == "legacy"
                && finding["diagnostic_code"] == "WARN_JSON_LEGACY_ESCAPE_MODE"
        })
        .expect("legacy finding");
    assert!(legacy.get("migration_recommendation").is_some());
}

#[test]
fn fixture_cleanup_survives_a_panicking_assertion() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let mut fixture_path = None;
    let mut log_root = None;
    let result = catch_unwind(AssertUnwindSafe(|| {
        let fixture = TempFixture::new("panic-cleanup");
        fixture_path = Some(fixture.path.to_path_buf());
        let command = sc_compose();
        log_root = Some(command.log_root_path().to_path_buf());
        assert!(std::hint::black_box(false), "controlled panic");
    }));
    assert!(result.is_err());
    assert!(!fixture_path.unwrap().exists());
    assert!(!log_root.unwrap().exists());
}

#[test]
fn validate_lint_json_reports_invalid_when_lint_fails() {
    let fixture = TempFixture::new("validate-lint-valid-flag");
    write_file(
        &fixture.path.join("error.json.j2"),
        "{\"value\": \"{{ value }}\"}\n",
    );
    write_file(
        &fixture.path.join("warning.json.j2"),
        "---\njson_escape_mode: legacy\n---\n{\"value\": \"{{ value }}\"}\n",
    );
    let root = fixture.path.to_str().expect("UTF-8 fixture root");
    let run = |template: &str| {
        crate::support::ScComposeCommand::validate_file(root, template)
            .args(["--var", "value=x", "--lint", "--json"])
            .run()
    };

    let error = run("error.json.j2");
    assert_eq!(error.status.code(), Some(2), "{error:?}");
    assert_eq!(parse_stdout(&error)["payload"]["valid"], false);

    let warning = run("warning.json.j2");
    assert_eq!(warning.status.code(), Some(0), "{warning:?}");
    let warning = parse_stdout(&warning);
    assert_eq!(warning["payload"]["valid"], true);
    assert!(
        warning["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "WARN_JSON_LEGACY_ESCAPE_MODE")
    );
}

#[test]
fn cdata_advice_is_lint_only_and_does_not_change_success_status() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    write_file(
        &root.join("fragment"),
        "prefix\n<a><![CDATA[{{ value }}]]></a>\n",
    );
    write_file(
        &root.join("main.xml.j2"),
        "---\nrequired_variables: [value]\n---\n@<fragment>\n",
    );
    for (command, extra, expected_count) in [
        ("lint", vec![], 1),
        ("validate", vec!["--lint", "--var", "value=plain"], 1),
        ("render", vec!["--var", "value=plain"], 0),
    ] {
        let mut invocation = sc_compose();
        invocation.arg(command);
        if command == "lint" {
            invocation.arg("main.xml.j2");
        } else {
            invocation.args(["--file", "main.xml.j2"]);
        }
        let output = invocation
            .arg("--root")
            .arg(&root)
            .arg("--json")
            .args(extra)
            .run();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let document = parse_stdout(&output);
        let warnings = document["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|diagnostic| {
                diagnostic["code"]
                    .as_str()
                    .unwrap()
                    .starts_with("WARN_LINT_CDATA_")
            })
            .collect::<Vec<_>>();
        assert_eq!(warnings.len(), expected_count, "{document}");
        if let Some(warning) = warnings.first() {
            assert_eq!(warning["code"], "WARN_LINT_CDATA_UNNEEDED");
            assert_eq!(warning["severity"], "warning");
            assert_eq!(warning["path"], root.join("fragment").display().to_string());
            assert_eq!(warning["line"], 2);
            assert_eq!(warning["column"], 13);
            assert_eq!(
                warning["include_chain"],
                serde_json::json!([root.join("main.xml.j2"), root.join("fragment")])
            );
        }
    }
}
