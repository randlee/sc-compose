#![allow(
    dead_code,
    reason = "shared helpers are selected by separate integration-test binaries"
)]

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

#[cfg(unix)]
#[path = "../../../test-support/fake_exec.rs"]
pub mod fake_exec;

#[path = "../../../test-support/fs_fixture.rs"]
pub mod fs_fixture;
pub use fs_fixture::{TempRoot, temp_root, write_file};

pub struct TempFixture {
    pub path: TempRoot,
}

impl TempFixture {
    pub fn new(label: &str) -> Self {
        Self {
            path: temp_root(label),
        }
    }

    pub fn path_with_fake_tools(&self) -> String {
        let mut paths = vec![self.path.join("fake-bin")];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        std::env::join_paths(paths)
            .expect("PATH entries")
            .to_string_lossy()
            .into_owned()
    }
}

pub struct ScComposeCommand {
    command: Command,
    stdin: Option<Stdio>,
    log_root: TempFixture,
    _env_root: TempFixture,
    env_root_path: PathBuf,
}

#[path = "../../../test-support/bounded_command.rs"]
pub(crate) mod bounded_command;

impl ScComposeCommand {
    pub fn render_file(root: impl AsRef<Path>, file: impl AsRef<OsStr>) -> Self {
        Self::file_command("render", root, file)
    }

    pub fn validate_file(root: impl AsRef<Path>, file: impl AsRef<OsStr>) -> Self {
        Self::file_command("validate", root, file)
    }

    fn file_command(operation: &str, root: impl AsRef<Path>, file: impl AsRef<OsStr>) -> Self {
        let mut command = sc_compose();
        command
            .args([operation, "--mode", "file", "--root"])
            .arg(root.as_ref())
            .arg("--file")
            .arg(file);
        command
    }

    pub fn run(&mut self) -> std::process::Output {
        match self.stdin.take() {
            Some(stdin) => bounded_command::run_command_with_stdin(&mut self.command, stdin),
            None => bounded_command::run_command(&mut self.command),
        }
    }

    pub fn log_root_path(&self) -> &Path {
        &self.log_root.path
    }

    pub fn arg<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Self {
        self.command.arg(arg);
        self
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.command.args(args);
        self
    }

    pub fn env<K, V>(&mut self, key: K, value: V) -> &mut Self
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.command.env(key, value);
        self
    }

    pub fn env_remove<K: AsRef<OsStr>>(&mut self, key: K) -> &mut Self {
        self.command.env_remove(key);
        self
    }

    pub fn stdin(&mut self, cfg: Stdio) -> &mut Self {
        self.stdin = Some(cfg);
        self
    }

    pub fn current_dir<P: AsRef<Path>>(&mut self, dir: P) -> &mut Self {
        self.command.current_dir(dir);
        self
    }

    pub fn status(&mut self) -> std::io::Result<std::process::ExitStatus> {
        match self.stdin.take() {
            Some(stdin) => bounded_command::try_run_command_with_stdin(&mut self.command, stdin),
            None => bounded_command::try_run_command(&mut self.command),
        }
        .map(|output| output.status)
    }
}

pub fn sc_compose() -> ScComposeCommand {
    let log_root = TempFixture::new("sc-compose-logs");
    let env_root = TempFixture::new("sc-compose-env");
    let env_root_path = env_root.path.to_path_buf();
    sc_compose_in(log_root, env_root, env_root_path)
}

fn sc_compose_in(
    log_root: TempFixture,
    env_root: TempFixture,
    env_root_path: PathBuf,
) -> ScComposeCommand {
    fs::create_dir_all(&env_root_path).expect("create isolated environment root");
    let home = env_root_path.join("home");
    let xdg_config_home = env_root_path.join("xdg-config");
    let appdata = env_root_path.join("appdata");
    let local_appdata = env_root_path.join("local-appdata");
    let xdg_data_home = env_root_path.join("xdg-data");
    fs::create_dir_all(&home).expect("create isolated HOME");
    fs::create_dir_all(&xdg_config_home).expect("create isolated XDG_CONFIG_HOME");
    fs::create_dir_all(&appdata).expect("create isolated APPDATA");
    fs::create_dir_all(&local_appdata).expect("create isolated LOCALAPPDATA");
    fs::create_dir_all(&xdg_data_home).expect("create isolated XDG_DATA_HOME");
    fs::create_dir_all(env_root_path.join(".sc")).expect("create isolated project config root");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sc-compose"));
    command
        .stdin(Stdio::null())
        .env("SC_LOG_ROOT", &log_root.path)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("XDG_CONFIG_HOME", &xdg_config_home)
        .env("APPDATA", &appdata)
        .env("LOCALAPPDATA", &local_appdata)
        .env("XDG_DATA_HOME", &xdg_data_home)
        .env_remove("SC_COMPOSE_DATA_DIR")
        .env_remove("SC_COMPOSE_TEMPLATE_DIR");
    for (key, _) in std::env::vars_os() {
        if key
            .to_str()
            .is_some_and(|name| name.starts_with("SC_COMPOSE__"))
        {
            command.env_remove(key);
        }
    }
    command.current_dir(&env_root_path);
    ScComposeCommand {
        command,
        stdin: None,
        log_root,
        _env_root: env_root,
        env_root_path,
    }
}

pub fn parse_stdout(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "sc-compose did not emit JSON: {error}; stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

pub fn json_ok(output: &std::process::Output) -> Value {
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let value = parse_stdout(output);
    assert_envelope(&value);
    value
}

pub fn json_err(output: &std::process::Output, exit: i32, code: &str) -> Value {
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let value = parse_stdout(output);
    assert_envelope(&value);
    assert_first_code(&value, code);
    value
}

pub fn assert_envelope(value: &Value) {
    assert_eq!(value["schema_version"], "1");
    assert!(value.get("payload").is_some());
    assert!(!value["payload"].is_null(), "payload must not be null");
    assert!(
        value["diagnostics"].is_array(),
        "diagnostics must be a JSON array, got: {:?}",
        value["diagnostics"]
    );
}

pub fn assert_first_code(value: &Value, code: &str) {
    assert_eq!(value["diagnostics"][0]["code"], code);
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .unwrap()
}

pub fn normalize_path_str(p: impl AsRef<Path>) -> String {
    let path = p.as_ref().to_string_lossy();
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    path.replace('\\', "/")
}

pub fn write_report_catalog(root: &Path, contents: &str) {
    write_file(
        &root.join("reports").join("catalog").join("reports.toml"),
        contents,
    );
}

#[allow(
    dead_code,
    reason = "shared CLI support is only used by selected branch-local tests"
)]
pub fn valid_report_catalog() -> &'static str {
    r#"
[[report]]
id = "sc-lint"
kind = "lint"
producer = "just lint"
required = true
entrypoint = "reports/latest/sc-lint/index.html"
metadata = "reports/latest/sc-lint/report.json"
"#
}

pub fn write_smoke_fixture(root: &Path) {
    write_file(
        &root
            .join("reports")
            .join("smoke")
            .join("reference-template.html.j2"),
        "---\nrequired_variables:\n  - title\n  - summary\n---\n<html><body><h1>{{ title }}</h1><p>{{ summary }}</p></body></html>\n",
    );
    write_file(
        &root.join("reports").join("smoke").join("sample-vars.json"),
        "{ \"title\": \"Smoke Report\", \"summary\": \"fixture\" }\n",
    );
}

pub fn write_render_many_fixture(root: &Path) {
    write_file(
        &root.join("reports").join("templates").join("panel.html.j2"),
        "<article>{{ metadata.title }}|{{ body }}|{{ output_path }}{% if sets %}|{{ sets | join(\",\") }}{% endif %}</article>\n",
    );
}

pub fn write_report_family_override(root: &Path) {
    write_file(
        &root
            .join("reports")
            .join("templates")
            .join("lint")
            .join("report.html.j2"),
        "{% extends \"base/report.html.j2\" %}\n{% block report_header %}<header class=\"report-header report-header-lint\"><h1>Lint override</h1><p>Lint override</p></header>{% endblock %}\n{% block panel_body %}<div class=\"panel-body panel-body-lint\">Override body marker</div>{% endblock %}\n",
    );
}

pub fn write_state_machine_spec(root: &Path, relative: &str) {
    write_file(
        &root.join(relative),
        r#"[spec]
kind = "state_machine"
id = "state-diagrams"
title = "State Diagrams"
renderer_targets = ["mermaid"]

[metadata]
sets = ["publish", "diagram"]

[[states]]
id = "accepted"
label = "Accepted"

[[states]]
id = "validated"
label = "Validated"
terminal = true

[[transitions]]
from = "accepted"
to = "validated"
event = "validate_ok"
guard = "input_valid"
effect = "store message"
"#,
    );
}

pub fn write_sql_query_spec(root: &Path, relative: &str) {
    write_file(
        &root.join(relative),
        r#"[spec]
kind = "sql_query"
id = "sql-diagrams"
title = "SQL Diagrams"
renderer_targets = ["mermaid"]

[sql_query]
purpose = "Summarize shipped orders"
tables_read = ["orders", "customers"]
tables_written = ["report_cache"]
filters = ["status = shipped"]
ordering = ["created_at DESC"]
cardinality = "many"
transactional_assumptions = ["read committed"]

[metadata]
sets = ["publish", "diagram"]
"#,
    );
}

pub fn copy_directory(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_directory(&path, &target);
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::copy(&path, &target).unwrap();
        }
    }
}

pub fn stage_phase_b_reference_assets(root: &Path) {
    copy_directory(&repo_root().join("examples"), &root.join("examples"));
    copy_directory(&repo_root().join("reports"), &root.join("reports"));
}

pub fn render_report_summary(root: &Path, vars_path: &str, output_path: &str) {
    if let Some(parent) = root.join(output_path).parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let output = crate::support::ScComposeCommand::render_file(
        root,
        "examples/report-evidence-summary.html.j2",
    )
    .arg("--var-file")
    .arg(root.join(vars_path))
    .arg("--output")
    .arg(root.join(output_path))
    .run();
    assert!(output.status.success(), "{output:?}");
}

pub fn write_large_report_evidence_vars(path: &Path) {
    let items = (0..160)
        .map(|idx| {
            serde_json::json!({
                "section_key": if idx % 2 == 0 { "evidence" } else { "diagrams" },
                "label": format!("Generated item {idx}"),
                "href": format!("reports/latest/generated/{idx}.html"),
                "status": if idx % 3 == 0 { serde_json::Value::String("latest".to_owned()) } else { serde_json::Value::Null },
                "note": format!("Generated note {}", "x".repeat(24)),
            })
        })
        .collect::<Vec<_>>();
    let payload = serde_json::json!({
        "report": {
            "title": "Large Report Evidence Summary",
            "family": "Phase B proof vehicle",
            "generated_at": "2026-05-27T03:40:00Z"
        },
        "summary": {
            "status": "PASS",
            "note": "Large payload compatibility check."
        },
        "sections": [
            { "key": "evidence", "title": "Evidence" },
            { "key": "diagrams", "title": "Diagrams" }
        ],
        "items": items
    });
    write_file(path, &serde_json::to_string_pretty(&payload).unwrap());
}

pub fn finalize_report(
    root: &Path,
    report_id: &str,
    kind: &str,
    entrypoint: &str,
    artifacts: &[&str],
) {
    let mut command = sc_compose();
    command
        .arg("reports")
        .arg("finalize")
        .arg("--root")
        .arg(root)
        .arg("--report-id")
        .arg(report_id)
        .arg("--kind")
        .arg(kind)
        .arg("--entrypoint")
        .arg(entrypoint)
        .arg("--archive");
    for artifact in artifacts {
        command.arg("--artifact").arg(artifact);
    }
    let output = command.run();
    assert!(output.status.success(), "{output:?}");
}

#[cfg(unix)]
pub fn create_symlink_if_supported(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[cfg(windows)]
pub fn create_symlink_if_supported(target: &Path, link: &Path) -> bool {
    use std::os::windows::fs::symlink_file;

    match symlink_file(target, link) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => false,
        Err(_) => false,
    }
}

pub fn extract_fixture(name: &str, ext: &str) -> (PathBuf, PathBuf) {
    let root = repo_root().join("crates/sc-composer/tests/fixtures/reverse-extract");
    (
        root.join(format!("{name}.{ext}.j2")),
        root.join(format!("{name}.{ext}")),
    )
}

pub fn extract_run(
    template: impl AsRef<OsStr>,
    rendered: impl AsRef<OsStr>,
    format: Option<&str>,
    json: bool,
) -> std::process::Output {
    let mut command = sc_compose();
    command.arg("extract").arg(template).arg(rendered);
    if let Some(format) = format {
        command.arg("--format").arg(format);
    }
    if json {
        command.arg("--json");
    }
    command.run()
}

pub const EXTRACT_FAILURES: &[(&str, &str)] = &[
    ("malformed", "ERR_EXTRACT_MALFORMED"),
    ("unsupported-filter", "ERR_EXTRACT_TEMPLATE_UNSUPPORTED"),
];

pub const XML_DIRTY_PREFIX_REJECTIONS: &[(&str, &str)] = &[
    ("xml-dirty-prefix-multiple-root", "ERR_EXTRACT_MALFORMED"),
    ("xml-dirty-prefix-malformed-suffix", "ERR_EXTRACT_MALFORMED"),
    (
        "xml-dirty-prefix-unterminated-comment",
        "ERR_EXTRACT_MALFORMED",
    ),
    ("xml-dirty-prefix-unterminated-pi", "ERR_EXTRACT_MALFORMED"),
    ("xml-dirty-prefix-ambiguous", "ERR_EXTRACT_MALFORMED"),
    ("xml-dirty-prefix-post-root", "ERR_EXTRACT_MALFORMED"),
    ("xml-dirty-prefix-doctype", "ERR_EXTRACT_UNSUPPORTED"),
];

#[cfg(test)]
mod tests {
    use super::{TempFixture, json_ok, normalize_path_str, sc_compose, sc_compose_in};

    #[test]
    fn sc_compose_defaults_to_isolated_env_root() {
        let mut command = sc_compose();
        let env_root = std::fs::canonicalize(&command.env_root_path).unwrap();
        let output = command.args(["init", "--json"]).run();

        assert!(output.status.success(), "{output:?}");
        let value = json_ok(&output);
        assert_eq!(
            value["payload"]["workspace_root"],
            normalize_path_str(env_root)
        );
    }

    #[test]
    fn sc_compose_ignores_a_host_ancestor_project_config() {
        let host_root = TempFixture::new("sc-compose-host-config");
        std::fs::create_dir_all(host_root.path.join(".sc"))
            .expect("create host project config directory");
        std::fs::write(
            host_root.path.join(".sc/sc-compose.toml"),
            "host_only_unknown_setting = true\n",
        )
        .expect("write host project config");
        let env_root_path = host_root.path.join("isolated-env");
        let log_root = TempFixture::new("sc-compose-host-config-logs");
        let mut command = sc_compose_in(log_root, host_root, env_root_path.clone());
        let output = command
            .args(["init", "--root"])
            .arg(env_root_path.join("new-workspace"))
            .arg("--json")
            .run();

        assert!(!output.status.success(), "{output:?}");
        let envelope: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("JSON init response");
        assert!(
            envelope["diagnostics"]
                .as_array()
                .expect("diagnostics array")
                .iter()
                .any(|diagnostic| diagnostic["code"] == "ERR_CONFIG_PARSE"),
            "expected the nonexistent root to fail configuration parsing: {envelope}"
        );
        assert!(
            envelope["diagnostics"]
                .as_array()
                .expect("diagnostics array")
                .iter()
                .all(|diagnostic| diagnostic["code"] != "WARN_CONFIG_UNKNOWN_KEY"),
            "the host ancestor config was loaded: {envelope}"
        );
        assert!(env_root_path.join(".sc").is_dir());
    }
}
