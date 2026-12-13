//! The sc-lint subprocess boundary owned by the CLI.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::anyhow;
use sc_composer::DiagnosticCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::CommandError;
use crate::cli::ScLintArgs;
use crate::print_json;

const RAW_REPORT_DIR: &str = "reports/latest/sc-lint/raw";
const REPORT_PATH: &str = "reports/latest/sc-lint/index.html";

const TARGET_REGISTRY_DIR: &str = ".sc/sc-lint/targets";

/// A command loaded from one `.sc/sc-lint/targets/<id>.toml` descriptor.
///
/// Descriptors are the target registry's sole source of truth. The command
/// shape is still checked before it reaches a subprocess, so a descriptor
/// cannot select an executable or smuggle shell syntax into the runner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScLintCommand {
    id: String,
    args: Vec<String>,
    local_template_contracts: bool,
    excluded_directories: Vec<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct TargetDescriptor {
    command: String,
    report_kind: String,
    #[serde(default)]
    excluded_directories: Vec<PathBuf>,
}

impl ScLintCommand {
    fn load(root: &Path, target: &str) -> Result<Self, CommandError> {
        let descriptor_target = descriptor_target(target);
        let path = root
            .join(TARGET_REGISTRY_DIR)
            .join(format!("{descriptor_target}.toml"));
        let contents = std::fs::read_to_string(&path).map_err(|error| {
            CommandError::usage_with_code(
                anyhow!("read sc-lint target descriptor {}: {error}", path.display()),
                DiagnosticCode::ErrConfigRead,
            )
        })?;
        let descriptor = toml::from_str::<TargetDescriptor>(&contents).map_err(|error| {
            CommandError::usage_with_code(
                anyhow!(
                    "parse sc-lint target descriptor {}: {error}",
                    path.display()
                ),
                DiagnosticCode::ErrConfigParse,
            )
        })?;
        if descriptor.report_kind != "lint" {
            return Err(CommandError::usage_with_code(
                anyhow!(
                    "sc-lint target descriptor {} must declare report_kind = \"lint\"",
                    path.display()
                ),
                DiagnosticCode::ErrConfigParse,
            ));
        }
        if descriptor.command == "template-contracts" {
            return Ok(Self {
                id: descriptor.command,
                args: Vec::new(),
                local_template_contracts: true,
                excluded_directories: descriptor.excluded_directories,
            });
        }
        let args = command_args(&descriptor.command).ok_or_else(|| {
            CommandError::usage_with_code(
                anyhow!(
                    "unsupported sc-lint command `{}` in {}",
                    descriptor.command,
                    path.display()
                ),
                DiagnosticCode::ErrConfigParse,
            )
        })?;
        Ok(Self {
            id: descriptor.command,
            args,
            local_template_contracts: false,
            excluded_directories: Vec::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ScLintOutcome {
    Pass,
    Findings,
    ConfigError,
    CapabilityError,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ScLintResult {
    pub(crate) command_id: String,
    pub(crate) target: String,
    pub(crate) outcome: ScLintOutcome,
    pub(crate) exit_status: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
    pub(crate) raw_payload: Value,
    pub(crate) diagnostics: Value,
    pub(crate) findings: Value,
    pub(crate) findings_count: usize,
    pub(crate) raw_artifact: String,
    pub(crate) report: String,
}

/// Execute exactly one allowlisted sc-lint command and materialize its report.
pub(crate) fn run_sc_lint(
    root: &Path,
    command: ScLintCommand,
    roots: &sc_compose_config::EffectiveRoots,
) -> Result<ScLintResult, CommandError> {
    let ScLintCommand {
        id,
        args,
        local_template_contracts,
        excluded_directories,
    } = command;
    let (stdout, stderr, raw_json, raw_payload, exit_status) = if local_template_contracts {
        run_local_template_contracts(root, roots, &excluded_directories)
    } else {
        run_external_sc_lint(root, &id, &args)?
    };
    let outcome = classify_outcome(&raw_payload, exit_status);
    let findings = payload_findings(&raw_payload)
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let findings_count = findings.as_array().map_or(0, Vec::len);
    let diagnostics = raw_payload
        .get("diagnostics")
        .cloned()
        .filter(|value| value.as_array().is_some_and(|items| !items.is_empty()))
        .or_else(|| raw_payload.get("error").map(|error| json!([error])))
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let diagnostics = normalize_diagnostics(diagnostics, outcome);
    let raw_path = root.join(RAW_REPORT_DIR).join(format!("{id}.json"));
    let report_path = root.join(REPORT_PATH);
    std::fs::create_dir_all(raw_path.parent().expect("raw artifact has a parent")).map_err(
        |error| {
            CommandError::usage_with_code(
                anyhow!("create sc-lint report directory: {error}"),
                DiagnosticCode::ErrRenderWrite,
            )
        },
    )?;
    std::fs::write(&raw_path, raw_json).map_err(|error| {
        CommandError::usage_with_code(
            anyhow!("write sc-lint raw JSON artifact: {error}"),
            DiagnosticCode::ErrRenderWrite,
        )
    })?;
    let result = ScLintResult {
        command_id: id.clone(),
        target: id,
        outcome,
        exit_status,
        stdout,
        stderr,
        raw_payload,
        diagnostics,
        findings,
        findings_count,
        raw_artifact: relative_path(root, &raw_path),
        report: relative_path(root, &report_path),
    };
    std::fs::create_dir_all(report_path.parent().expect("report has a parent")).map_err(
        |error| {
            CommandError::usage_with_code(
                anyhow!("create sc-lint report directory: {error}"),
                DiagnosticCode::ErrRenderWrite,
            )
        },
    )?;
    std::fs::write(&report_path, render_html_report(&result)).map_err(|error| {
        CommandError::usage_with_code(
            anyhow!("write sc-lint HTML report: {error}"),
            DiagnosticCode::ErrRenderWrite,
        )
    })?;
    Ok(result)
}

fn run_local_template_contracts(
    root: &Path,
    roots: &sc_compose_config::EffectiveRoots,
    excluded_directories: &[PathBuf],
) -> (String, String, String, Value, Option<i32>) {
    match crate::commands::template_lint::lint_repository_templates(
        root,
        roots,
        excluded_directories,
    ) {
        Ok(report) => (
            report.raw_json.clone(),
            String::new(),
            report.raw_json,
            report.payload,
            Some(report.exit_status),
        ),
        Err(error) => {
            let payload = json!({
                "ok": false,
                "command": "template-contracts",
                "error": {
                    "code": "CLI.CONFIG_ERROR",
                    "kind": "configuration",
                    "message": error.to_string(),
                },
                "data": {
                    "status": "config_error",
                    "findings": [],
                    "context_backed_render": false,
                },
                "diagnostics": [],
            });
            let raw_json = format!("{payload:#}");
            (raw_json.clone(), String::new(), raw_json, payload, Some(3))
        }
    }
}

fn run_external_sc_lint(
    root: &Path,
    id: &str,
    args: &[String],
) -> Result<(String, String, String, Value, Option<i32>), CommandError> {
    let executable = find_sc_lint_executable().map_err(|error| {
        CommandError::usage_with_code(
            anyhow!("sc-lint capability unavailable for {id}: {error}"),
            DiagnosticCode::ErrConfigMode,
        )
    })?;
    let output = sc_lint_process(&executable)
        .args(["--json", "--root"])
        .arg(root)
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| {
            CommandError::usage_with_code(
                anyhow!("sc-lint capability unavailable for {id}: {error}"),
                DiagnosticCode::ErrConfigMode,
            )
        })?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let (raw_json, raw_payload) = parse_raw_payload(&stdout, &stderr, id);
    Ok((stdout, stderr, raw_json, raw_payload, output.status.code()))
}

fn find_sc_lint_executable() -> io::Result<PathBuf> {
    let path = std::env::var_os("PATH").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "PATH is not set; install sc-lint")
    })?;
    #[cfg(windows)]
    let names: &[&str] = &["sc-lint.exe", "sc-lint.cmd", "sc-lint.bat", "sc-lint"];
    #[cfg(not(windows))]
    let names: &[&str] = &["sc-lint"];
    for directory in std::env::split_paths(&path) {
        for name in names {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "sc-lint was not found on PATH; install it before running lint",
    ))
}

fn sc_lint_process(executable: &Path) -> Command {
    #[cfg(windows)]
    if matches!(
        executable
            .extension()
            .and_then(|extension| extension.to_str()),
        Some("cmd" | "bat")
    ) {
        let mut command = Command::new("cmd.exe");
        command.args(["/D", "/C"]).arg(executable);
        return command;
    }
    Command::new(executable)
}

fn parse_raw_payload(stdout: &str, stderr: &str, command_id: &str) -> (String, Value) {
    let error = match serde_json::from_str::<Value>(stdout) {
        Ok(payload) => return (stdout.to_owned(), payload),
        Err(error) => error,
    };
    if let Ok(payload) = serde_json::from_str(stderr) {
        return (stderr.to_owned(), payload);
    }
    let payload = json!({
        "ok": false,
        "command": command_id,
        "error": {
            "code": "CLI.BACKEND_PROTOCOL_ERROR",
            "kind": "backend_protocol",
            "message": format!("sc-lint returned invalid JSON: {error}"),
        },
        "diagnostics": [],
    });
    (format!("{payload:#}"), payload)
}

pub(crate) fn run_sc_lint_command(
    json: bool,
    args: &ScLintArgs,
    roots: &sc_compose_config::EffectiveRoots,
) -> Result<i32, CommandError> {
    let command = ScLintCommand::load(&args.root, &args.target)?;
    let result = run_sc_lint(&args.root, command, roots)?;
    let exit_status = lint_exit_code(result.outcome);
    if json {
        print_json(&result, Vec::new()).map_err(CommandError::usage)?;
    } else {
        println!(
            "{}: {:?} ({} findings; report {})",
            result.command_id, result.outcome, result.findings_count, result.report
        );
        if !result.stderr.trim().is_empty() {
            eprintln!("{}", result.stderr.trim());
        }
    }
    Ok(exit_status)
}

fn lint_exit_code(outcome: ScLintOutcome) -> i32 {
    match outcome {
        ScLintOutcome::Pass | ScLintOutcome::Findings => crate::exit_codes::SUCCESS,
        ScLintOutcome::ConfigError | ScLintOutcome::CapabilityError => {
            crate::exit_codes::USAGE_FAIL
        }
        ScLintOutcome::Failed => crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
    }
}

fn descriptor_target(target: &str) -> String {
    match target {
        "fast" | "full" | "ci" => format!("lint-{target}"),
        "ci-all" => String::from("ci"),
        _ => target.to_owned(),
    }
}

fn command_args(command: &str) -> Option<Vec<String>> {
    if command == "ci" {
        return Some(vec![String::from("ci")]);
    }
    let (family, target) = command.split_once('.')?;
    if !matches!(family, "lint" | "view" | "check" | "clippy")
        || target.is_empty()
        || !target.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
    {
        return None;
    }
    Some(vec![family.to_owned(), target.to_owned()])
}

fn classify_outcome(payload: &Value, exit_status: Option<i32>) -> ScLintOutcome {
    let code = payload
        .get("error")
        .and_then(|error| error.get("code"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let error_text = payload
        .get("error")
        .map(std::string::ToString::to_string)
        .unwrap_or_default();
    let missing_view_utility = code == "CLI.BACKEND_PROTOCOL_ERROR"
        && payload
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(Value::as_str)
            == Some("sc-lint-view-findings returned malformed adapter json");
    if code == "CLI.CONFIG_ERROR"
        || missing_view_utility
        || (code == "profile.steps_failed" && profile_missing_sc_lint_runtime(payload))
        || (code == "CLI.BACKEND_EXEC_FAILURE"
            && error_text.contains(".just/")
            && (error_text.contains("can't open file") || error_text.contains("No such file")))
    {
        return ScLintOutcome::ConfigError;
    }
    if code.contains("CAPABILITY") {
        return ScLintOutcome::CapabilityError;
    }
    let findings = payload_findings(payload)
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let reported_finding_failure = findings > 0
        && ((payload.get("ok").and_then(Value::as_bool) == Some(true) && exit_status == Some(10))
            || (payload_status(payload) == Some("fail") && matches!(exit_status, Some(5 | 10))));
    if reported_finding_failure {
        return ScLintOutcome::Findings;
    }
    if payload.get("ok").and_then(Value::as_bool) == Some(true) && exit_status == Some(0) {
        if findings == 0 {
            ScLintOutcome::Pass
        } else {
            ScLintOutcome::Findings
        }
    } else {
        ScLintOutcome::Failed
    }
}

/// sc-lint 0.8.6 composite profiles run each utility as `python -m sc_lint.<module>`,
/// so an absent sc-lint Python runtime surfaces as `profile.steps_failed` with every
/// failed step reporting `ModuleNotFoundError` for `sc_lint`. That is an environment
/// configuration fault, not a lint failure; any other failed step keeps it `Failed`.
fn profile_missing_sc_lint_runtime(payload: &Value) -> bool {
    payload
        .pointer("/error/details/failed_steps")
        .and_then(Value::as_array)
        .filter(|steps| !steps.is_empty())
        .is_some_and(|steps| {
            steps.iter().all(|step| {
                step.get("message")
                    .and_then(Value::as_str)
                    .is_some_and(reports_missing_sc_lint_module)
            })
        })
}

fn reports_missing_sc_lint_module(message: &str) -> bool {
    const MARKER: &str = "ModuleNotFoundError: No module named ";
    message.match_indices(MARKER).any(|(index, _)| {
        let module = message[index + MARKER.len()..]
            .trim_start_matches(['\'', '"'])
            .strip_prefix("sc_lint");
        module.is_some_and(|rest| {
            !rest
                .chars()
                .next()
                .is_some_and(|next| next.is_ascii_alphanumeric() || next == '_')
        })
    })
}

fn payload_findings(payload: &Value) -> Option<&Value> {
    payload
        .get("data")
        .and_then(|data| data.get("findings"))
        .or_else(|| {
            payload
                .get("error")
                .and_then(|error| error.get("details"))
                .and_then(|details| details.get("findings"))
        })
}

fn payload_status(payload: &Value) -> Option<&str> {
    payload
        .get("data")
        .and_then(|data| data.get("status"))
        .or_else(|| {
            payload
                .get("error")
                .and_then(|error| error.get("details"))
                .and_then(|details| details.get("status"))
        })
        .and_then(Value::as_str)
}

fn normalize_diagnostics(mut diagnostics: Value, outcome: ScLintOutcome) -> Value {
    if outcome == ScLintOutcome::ConfigError
        && let Some(items) = diagnostics.as_array_mut()
    {
        for item in items {
            if let Some(object) = item.as_object_mut() {
                object.insert(
                    String::from("code"),
                    Value::String(String::from("CLI.CONFIG_ERROR")),
                );
            }
        }
    }
    diagnostics
}

fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn render_html_report(result: &ScLintResult) -> String {
    let status = format!("{:?}", result.outcome).to_lowercase();
    let diagnostics = pretty_json(&result.diagnostics);
    let findings = pretty_json(&result.findings);
    let payload = pretty_json(&result.raw_payload);
    let command = result.command_id.as_str();
    let mut html = String::new();
    let _ = write!(
        html,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint {}</title><style>body{{font:16px system-ui;max-width:1100px;margin:2rem auto;padding:0 1rem}}.pass{{color:#176b2c}}.findings,.failed,.config_error,.capability_error{{color:#9b1c1c}}pre{{background:#f5f5f5;padding:1rem;overflow:auto}}dt{{font-weight:700;margin-top:.75rem}}</style></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd>{}</dd><dt>Status</dt><dd class=\"{}\">{}</dd><dt>Exit status</dt><dd>{:?}</dd><dt>Findings</dt><dd>{}</dd><dt>Raw payload</dt><dd><a href=\"{}\">{}</a></dd></dl><h2>Diagnostics</h2><pre>{}</pre><h2>Findings</h2><pre>{}</pre><h2>stderr</h2><pre>{}</pre><details><summary>Full JSON envelope</summary><pre>{}</pre></details></body></html>",
        html_escape(command),
        html_escape(command),
        status,
        status,
        result.exit_status,
        result.findings_count,
        html_escape(&result.raw_artifact["reports/latest/sc-lint/".len()..]),
        html_escape(&result.raw_artifact),
        html_escape(&diagnostics),
        html_escape(&findings),
        html_escape(&result.stderr),
        html_escape(&payload),
    );
    html
}

fn pretty_json(value: &Value) -> String {
    format!("{value:#}")
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::{
        ScLintOutcome, classify_outcome, command_args, descriptor_target, lint_exit_code,
        parse_raw_payload, payload_findings, pretty_json,
    };
    use serde_json::json;

    #[test]
    fn backend_payload_uses_stdout_then_stderr_and_retains_stdout_error() {
        let stdout = r#"{"source":"stdout"}"#;
        let stderr = r#"{"source":"stderr"}"#;
        let (raw, payload) = parse_raw_payload(stdout, stderr, "lint.test");
        assert_eq!(raw, stdout);
        assert_eq!(payload["source"], "stdout");
        let (raw, payload) = parse_raw_payload("{bad", stderr, "lint.test");
        assert_eq!(raw, stderr);
        assert_eq!(payload["source"], "stderr");
        let (raw, payload) = parse_raw_payload("{bad", "[bad", "lint.test");
        assert_eq!(raw, serde_json::to_string_pretty(&payload).unwrap());
        let error = serde_json::from_str::<serde_json::Value>("{bad").unwrap_err();
        assert_eq!(payload["command"], "lint.test");
        assert_eq!(payload["error"]["code"], "CLI.BACKEND_PROTOCOL_ERROR");
        assert_eq!(
            payload["error"]["message"],
            format!("sc-lint returned invalid JSON: {error}")
        );
    }

    #[test]
    fn html_pretty_json_matches_pretty_serializer_bytes() {
        let value = json!({"nested": [true, null, {"text": "line\nquoted\""}]});
        assert_eq!(
            pretty_json(&value),
            serde_json::to_string_pretty(&value).unwrap()
        );
    }

    #[test]
    fn descriptor_command_shape_is_closed_to_sc_lint_subcommands() {
        assert_eq!(descriptor_target("full"), "lint-full");
        assert_eq!(descriptor_target("ci-all"), "ci");
        assert_eq!(
            command_args("lint.sc-boundary"),
            Some(vec![String::from("lint"), String::from("sc-boundary")])
        );
        assert!(command_args("sh.-c").is_none());
        assert!(command_args("arbitrary-shell-command").is_none());
    }

    #[test]
    fn outcome_distinguishes_pass_findings_and_error_classes() {
        let error_findings = json!({"ok": false, "error": {"code": "CLI.BACKEND_EXEC_FAILURE", "details": {"status": "fail", "findings": [{"rule_id": "RULE-1", "path": "src/lib.rs"}]}}});
        assert_eq!(
            payload_findings(&error_findings).unwrap()[0]["rule_id"],
            "RULE-1"
        );
        assert_eq!(
            classify_outcome(
                &json!({"ok": false, "error": {"code": "CLI.BACKEND_EXEC_FAILURE", "details": {"status": "fail", "findings": [{"rule_id": "RULE-1"}]}}}),
                Some(5)
            ),
            ScLintOutcome::Findings
        );
        assert_eq!(
            classify_outcome(
                &json!({"ok": false, "error": {"code": "CLI.BACKEND_EXEC_FAILURE", "details": {"status": "fail", "findings": []}}}),
                Some(5)
            ),
            ScLintOutcome::Failed
        );
        assert_eq!(
            classify_outcome(
                &json!({"ok": false, "error": {"code": "CLI.CONFIG_ERROR", "details": {"status": "fail", "findings": ["bad"]}}}),
                Some(3)
            ),
            ScLintOutcome::ConfigError
        );
        assert_eq!(
            classify_outcome(&json!({"ok": true, "data": {"findings": []}}), Some(0)),
            ScLintOutcome::Pass
        );
        assert_eq!(
            classify_outcome(
                &json!({"ok": true, "data": {"findings": [{"rule": "x"}]}}),
                Some(0)
            ),
            ScLintOutcome::Findings
        );
        assert_eq!(
            classify_outcome(
                &json!({"ok": false, "error": {"code": "CLI.CONFIG_ERROR"}}),
                Some(3)
            ),
            ScLintOutcome::ConfigError
        );
        assert_eq!(
            classify_outcome(
                &json!({"ok": false, "error": {"code": "CLI.CAPABILITY_ERROR"}}),
                Some(4)
            ),
            ScLintOutcome::CapabilityError
        );
        assert_eq!(
            classify_outcome(
                &json!({
                    "ok": false,
                    "error": {
                        "code": "CLI.BACKEND_PROTOCOL_ERROR",
                        "message": "sc-lint-view-findings returned malformed adapter json"
                    }
                }),
                Some(6)
            ),
            ScLintOutcome::ConfigError
        );
    }

    #[test]
    fn outcome_classifies_current_sc_lint_findings_exit() {
        let payload = json!({
            "ok": true,
            "command": "lint.sc-boundary",
            "data": {
                "version": "0.8.6",
                "status": "fail",
                "findings": [{"rule_id": "SCB-DEPENDENCY-001"}]
            }
        });
        assert_eq!(
            classify_outcome(&payload, Some(10)),
            ScLintOutcome::Findings
        );
        assert_eq!(
            payload_findings(&payload)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn outcome_classifies_findings_in_backend_error_details() {
        let payload = json!({
            "ok": false,
            "error": {
                "code": "CLI.BACKEND_EXEC_FAILURE",
                "details": {
                    "status": "fail",
                    "findings": [{"rule_id": "SCB-DEPENDENCY-001"}]
                }
            }
        });
        assert_eq!(classify_outcome(&payload, Some(5)), ScLintOutcome::Findings);
        assert_eq!(
            payload_findings(&payload)
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    fn profile_failure(messages: &[&str]) -> serde_json::Value {
        let failed_steps: Vec<_> = messages
            .iter()
            .enumerate()
            .map(|(index, message)| json!({"name": format!("step-{index}"), "message": message}))
            .collect();
        json!({
            "ok": false,
            "command": "lint.full",
            "error": {
                "code": "profile.steps_failed",
                "kind": "backend_failure",
                "details": {"failed_steps": failed_steps}
            }
        })
    }

    // Verbatim sc-lint 0.8.6 step message from a profile run without the sc_lint runtime.
    const MISSING_RUNTIME_0_8_6: &str = "deny failed: stdout:\n\nstderr:\n/opt/homebrew/opt/python@3.14/bin/python3.14: Error while finding module specification for 'sc_lint.lint_cargo_deny' (ModuleNotFoundError: No module named 'sc_lint')";

    #[test]
    fn profile_missing_sc_lint_runtime_is_config_error() {
        let payload = profile_failure(&[
            MISSING_RUNTIME_0_8_6,
            "spell failed: stderr:\nModuleNotFoundError: No module named sc_lint",
        ]);
        assert_eq!(
            classify_outcome(&payload, Some(5)),
            ScLintOutcome::ConfigError
        );
    }

    #[test]
    fn profile_step_failures_other_than_missing_runtime_stay_failed() {
        let genuine = "deny failed: stdout:\nLINT-FULL-FINDING-001 fixture full-profile finding";
        for payload in [
            profile_failure(&[MISSING_RUNTIME_0_8_6, genuine]),
            profile_failure(&[genuine]),
            profile_failure(&["deny failed: ModuleNotFoundError: No module named 'yaml'"]),
            profile_failure(&["deny failed: ModuleNotFoundError: No module named 'sc_lint_extra'"]),
            profile_failure(&[]),
            json!({"ok": false, "error": {"code": "profile.steps_failed", "details": {}}}),
            json!({"ok": false, "error": {"code": "CLI.BACKEND_EXEC_FAILURE", "details": {
                "failed_steps": [{"name": "deny", "message": MISSING_RUNTIME_0_8_6}]
            }}}),
        ] {
            assert_eq!(
                classify_outcome(&payload, Some(5)),
                ScLintOutcome::Failed,
                "{payload}"
            );
        }
    }

    #[test]
    fn lint_exit_codes_follow_cli_contract() {
        assert_eq!(lint_exit_code(ScLintOutcome::Pass), 0);
        assert_eq!(lint_exit_code(ScLintOutcome::Findings), 0);
        assert_eq!(lint_exit_code(ScLintOutcome::ConfigError), 3);
        assert_eq!(lint_exit_code(ScLintOutcome::CapabilityError), 3);
        assert_eq!(lint_exit_code(ScLintOutcome::Failed), 2);
    }
}
