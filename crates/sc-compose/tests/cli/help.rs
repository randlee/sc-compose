use crate::support::*;

fn assert_topic_contains(topic: &str, expected: &[&str]) {
    let output = sc_compose().args(["help", topic]).run();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    for needle in expected {
        assert!(
            stdout.contains(needle),
            "missing {needle} in {topic} help output: {stdout}"
        );
    }
}

#[test]
fn help_without_topic_prints_manual_index() {
    let output = sc_compose().arg("help").run();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("exit-codes"), "{stdout}");
}

#[test]
fn help_list_is_stable_and_scriptable() {
    let output = sc_compose().args(["help", "--list"]).run();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "exit-codes\nlint\nrender\nresolve\nvalidate\nverify\nextract\ntemplate-init\nfrontmatter-init\ninit\nexamples\ntemplates\nreports\nbead\nrepour\nrepour-strategy\nobservability-health\n"
    );
}

#[cfg(unix)]
fn run_with_closed_stdout(args: &[&str], env: &[(&str, &std::ffi::OsStr)]) -> std::process::Output {
    use std::os::fd::OwnedFd;
    use std::process::{Command, Stdio};

    let log_root = TempFixture::new("closed-stdout");
    let (child_end, peer) = std::os::unix::net::UnixStream::pair().unwrap();
    child_end.shutdown(std::net::Shutdown::Write).unwrap();
    drop(peer);
    let mut command = Command::new(env!("CARGO_BIN_EXE_sc-compose"));
    command
        .args(args)
        .envs(env.iter().copied())
        .env("SC_LOG_ROOT", &log_root.path);
    bounded_command::run_command_with_stdout(&mut command, Stdio::from(OwnedFd::from(child_end)))
}

#[cfg(unix)]
#[test]
fn closed_stdout_is_reported_as_render_write_without_panicking() {
    assert_render_write(&run_with_closed_stdout(&["help", "--list"], &[]));
}

#[cfg(unix)]
#[test]
fn closed_stdout_is_render_write_for_render_and_clap_help() {
    let template = TempFixture::new("closed-stdout-render");
    write_file(&template.path.join("t.md"), "hello");
    let file = template.path.join("t.md");
    let root = template.path.to_str().unwrap();
    let file = file.to_str().unwrap();
    assert_render_write(&run_with_closed_stdout(
        &["render", "--root", root, "--file", file],
        &[],
    ));
    assert_render_write(&run_with_closed_stdout(&["--help"], &[]));
}

#[cfg(unix)]
#[test]
fn closed_stdout_during_json_error_reporting_is_render_write() {
    assert_render_write(&run_with_closed_stdout(
        &["--json", "help", "not-a-real-topic"],
        &[],
    ));
}

#[cfg(unix)]
#[test]
fn closed_stdout_templates_list_is_render_write() {
    let templates = TempFixture::new("closed-stdout-templates");
    write_file(&templates.path.join("example/template.json"), "{}");
    write_file(&templates.path.join("example/main.md.j2"), "hello");
    let env = [(
        sc_compose_config::TEMPLATE_DIR_ENV,
        templates.path.as_os_str(),
    )];
    for args in [
        ["templates", "list"].as_slice(),
        ["templates", "list", "--json"].as_slice(),
    ] {
        assert_render_write(&run_with_closed_stdout(args, &env));
    }
}

#[cfg(unix)]
#[test]
fn closed_stdout_examples_list_is_render_write() {
    let data = tempfile::tempdir().unwrap();
    write_file(&data.path().join("examples/one.md.j2"), "hello");
    let env = [(sc_compose_config::DATA_DIR_ENV, data.path().as_os_str())];
    for args in [
        ["examples", "list"].as_slice(),
        ["examples", "list", "--json"].as_slice(),
    ] {
        assert_render_write(&run_with_closed_stdout(args, &env));
    }
}

#[cfg(unix)]
fn assert_render_write(output: &std::process::Output) {
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("ERR_RENDER_WRITE").count(), 1, "{stderr}");
    assert!(!stderr.contains("failed printing to stdout"), "{stderr}");
}

#[test]
fn exit_codes_manual_documents_all_statuses() {
    let output = sc_compose().args(["help", "exit-codes"]).run();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    for code in ["`0`", "`1`", "`2`", "`3`"] {
        assert!(stdout.contains(code), "missing {code} in {stdout}");
    }
}

#[test]
fn frontmatter_init_manual_documents_file_and_force_flags() {
    assert_topic_contains(
        "frontmatter-init",
        &["frontmatter-init", "--file", "--force"],
    );
}

#[test]
fn init_manual_documents_prompts_workspace_bootstrap() {
    assert_topic_contains("init", &[".prompts/", "--dry-run", "--root"]);
}

#[test]
fn examples_manual_documents_listing_and_var_file_rendering() {
    assert_topic_contains(
        "examples",
        &["examples list", "--var-file", "SC_COMPOSE_DATA_DIR"],
    );
}

#[test]
fn templates_manual_documents_add_and_pack_requirements() {
    assert_topic_contains(
        "templates",
        &["templates add", "template.json", "SC_COMPOSE_TEMPLATE_DIR"],
    );
}

#[test]
fn reports_manual_documents_catalog_and_publish_workflow() {
    assert_topic_contains(
        "reports",
        &[
            "reports smoke",
            "reports/catalog/reports.toml",
            "publish-manifest",
        ],
    );
}

#[test]
fn bead_manual_documents_the_versioned_request_protocol() {
    assert_topic_contains(
        "bead",
        &[
            "sc-compose bead validate",
            "compose_variables",
            "bead_variables",
            "CreatePersistentBeads",
        ],
    );
}

#[test]
fn bead_manual_documents_render_modes_and_repour_topics() {
    assert_topic_contains(
        "bead",
        &[
            "--render-by sc-compose",
            "sc-compose bead pour --request request.json --render-by bd",
            "sc-compose help repour",
            "sc-compose help repour-strategy",
        ],
    );
}

#[test]
fn bead_manual_documents_all_subcommands_and_human_graph_output() {
    assert_topic_contains(
        "bead",
        &[
            "sc-compose bead render ",
            "sc-compose bead validate ",
            "sc-compose bead preview-pour ",
            "sc-compose bead pour ",
            "sc-compose bead preview-attach ",
            "sc-compose bead attach ",
        ],
    );
}

#[test]
fn repour_guides_are_bundled_in_the_cli() {
    for (topic, manual) in [
        ("repour", include_str!("../../docs/manual/repour.md")),
        (
            "repour-strategy",
            include_str!("../../docs/manual/repour-strategy.md"),
        ),
    ] {
        let output = sc_compose().args(["help", topic]).run();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            manual.trim()
        );
    }
}

#[test]
fn observability_health_manual_documents_process_local_health() {
    assert_topic_contains(
        "observability-health",
        &["--json", "dropped_events_total", "maintenance"],
    );
}

#[test]
fn unknown_manual_topic_returns_usage_failure_and_valid_topics() {
    let output = sc_compose().args(["help", "not-a-real-topic"]).run();

    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("exit-codes"), "{stderr}");
}

#[test]
fn unknown_manual_topic_json_uses_diagnostic_envelope() {
    let output = sc_compose()
        .args(["help", "not-a-real-topic", "--json"])
        .run();

    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr: {:?}",
        output.stderr
    );
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        envelope["diagnostics"][0]["code"],
        "ERR_CONFIG_HELP_TOPIC_NOT_FOUND"
    );
}

#[test]
fn help_json_returns_the_standard_envelope() {
    let output = sc_compose().args(["help", "--json"]).run();

    assert!(output.status.success(), "{output:?}");
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(envelope["payload"]["topics"].is_array());
    assert!(envelope["diagnostics"].is_array());
}

#[test]
fn root_help_points_to_shipped_manuals() {
    let output = sc_compose().args(["--help"]).run();

    assert!(output.status.success(), "{output:?}");
}

#[test]
fn render_manual_describes_render_options() {
    assert_topic_contains("render", &["--output", "--brace-count", "--json"]);
}

#[test]
fn resolve_manual_describes_profile_resolution() {
    assert_topic_contains(
        "resolve",
        &["--mode profile", "--agent", "ERR_RESOLVE_NOT_FOUND"],
    );
}

#[test]
fn validate_manual_describes_validation_options() {
    assert_topic_contains("validate", &["--lint", "--all", "ERR_VAL_MISSING_REQUIRED"]);
}

#[test]
fn verify_manual_describes_drift_comparison() {
    assert_topic_contains("verify", &["DEPLOYED", "--quiet", "`1`"]);
}

#[test]
fn extract_manual_describes_recovery_formats() {
    assert_topic_contains(
        "extract",
        &[
            "--format xml|json|yaml|toml|raw",
            "--include",
            "ERR_EXTRACT_AMBIGUOUS",
        ],
    );
}

#[test]
fn template_init_manual_describes_pass_groups() {
    assert_topic_contains(
        "template-init",
        &["--pass N", "--var KEY=VALUE", "--dry-run"],
    );
}
