mod support;

use serde_json::Value;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use support::{sc_compose, temp_root, write_file};

fn assert_second_variable_reader_is_refused(command: &str) {
    let root = temp_root("single-stdin-source");
    write_file(&root.join("template.j2"), "{{ name }}");
    write_file(&root.join("deployed.md"), "from-stdin");
    {
        let mut invocation = Command::new(env!("CARGO_BIN_EXE_sc-compose"));
        invocation.arg(if command == "verify-all" {
            "verify"
        } else {
            command
        });
        invocation.arg("--root").arg(&root).arg("--json");
        if command == "resolve" {
            invocation.args(["--mode", "profile", "--agent", "sample"]);
        } else {
            invocation.args(["--mode", "file", "--file", "template.j2"]);
        }
        if command.starts_with("verify") {
            invocation.arg(root.join("deployed.md"));
        }
        if command == "verify-all" {
            invocation.args(["--all", "--pass", "1"]);
        }
        invocation.args(["--var-file", "-", "--var-file", "-"]);
        let mut child = invocation
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"name":"from-stdin"}"#)
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(2), "{command}: {output:?}");
        assert_eq!(
            value["diagnostics"][0]["code"], "ERR_RENDER_STDIN_DOUBLE_READ",
            "{command}: {value}"
        );
    }
}

#[test]
fn resolve_refuses_a_second_variable_stdin_reader() {
    assert_second_variable_reader_is_refused("resolve");
}
#[test]
fn validate_refuses_a_second_variable_stdin_reader() {
    assert_second_variable_reader_is_refused("validate");
}
#[test]
fn verify_refuses_a_second_variable_stdin_reader() {
    assert_second_variable_reader_is_refused("verify");
}
#[test]
fn verify_all_refuses_a_second_variable_stdin_reader() {
    assert_second_variable_reader_is_refused("verify-all");
}

fn assert_command_lifecycle(arguments: &[&str], expected_action: &str) {
    {
        let mut command = sc_compose();
        let log = command.log_root_path().join("logs/sc-compose.log.jsonl");
        let output = command.args(arguments).output().unwrap();
        let events = match fs::read_to_string(log) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => panic!("read command log: {error}"),
        }
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|value| value["target"] == "compose.command")
        .collect::<Vec<_>>();
        assert_eq!(events.len(), 2, "{arguments:?}: {output:?}");
        assert_eq!(events[0]["action"], "started");
        assert_eq!(events[0]["fields"]["command"], arguments[0]);
        assert_eq!(events[0]["fields"]["json_output"], true);
        assert_eq!(
            events[1]["fields"]["exit_code"],
            output.status.code().unwrap()
        );
        assert_eq!(events[1]["action"], expected_action);
    }
}

#[test]
fn help_emits_one_complete_command_lifecycle() {
    assert_command_lifecycle(&["help", "--list", "--json"], "completed");
}
#[test]
fn bead_emits_one_complete_command_lifecycle() {
    assert_command_lifecycle(
        &[
            "bead",
            "validate",
            "--request",
            "missing-request.json",
            "--json",
        ],
        "completed",
    );
}

#[test]
fn failed_help_emits_one_failed_command_lifecycle() {
    assert_command_lifecycle(&["help", "unknown-topic", "--json"], "failed");
}

#[test]
fn one_stdin_pass_file_supplies_both_union_and_pass_defaults() {
    let root = temp_root("single-pass-stdin");
    write_file(&root.join("template.j2"), "{{ name }}");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sc-compose"))
        .args(["render", "--root"])
        .arg(&root)
        .args([
            "--file",
            "template.j2",
            "--all",
            "--pass",
            "1",
            "--var-file",
            "-",
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"name":"from-stdin"}"#)
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["payload"]["body"], "from-stdin");
}
