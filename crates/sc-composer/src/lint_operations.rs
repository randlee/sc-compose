//! Shared lint operations and repository sweep artifacts.

use crate::messages::{DOCTYPE_HTML_HTML, WRITE_TEMPLATE_LINT};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    ComposeError, ComposePolicy, ComposeRequest, ConfigError, ConfiningRoot, Diagnostic,
    DiagnosticCode, DiagnosticSeverity, RenderCheckMeta, RenderCheckReport,
    lint_repository_templates,
};

/// Lint result for named templates or a repository sweep.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum LintReport {
    /// Named-template lint result.
    Named(NamedLintReport),
    /// Repository sweep result.
    Repository(RepositoryLintReport),
}

impl LintReport {
    /// Diagnostics presented alongside the result payload.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        match self {
            Self::Named(report) => &report.diagnostics,
            Self::Repository(_) => &[],
        }
    }
}

/// Lint the named templates, or sweep the repository when none are named.
///
/// # Errors
/// Returns a resolution, configuration, or artifact-writing error.
pub fn lint(
    templates: &[PathBuf],
    root: &ConfiningRoot,
    policy: &ComposePolicy,
) -> Result<LintReport, ComposeError> {
    if templates.is_empty() {
        lint_repository_report(root.as_path(), &policy.allowed_roots).map(LintReport::Repository)
    } else {
        lint_templates(templates, root, policy).map(LintReport::Named)
    }
}

/// Static lint reports for the requested templates.
#[derive(Debug, Serialize)]
pub struct NamedLintReport {
    /// One static-only report per requested template, in input order.
    pub templates: Vec<RenderCheckReport>,
    /// Findings with the effective mode and repository-compatible migration guidance.
    pub findings: Vec<Value>,
    /// Whether all requested templates have no error diagnostics.
    pub valid: bool,
    /// Combined diagnostics, presented beside the serialized payload.
    #[serde(skip)]
    pub diagnostics: Vec<Diagnostic>,
}

/// Lint named templates using the same request and policy on every surface.
///
/// # Errors
/// Returns the native resolution, include, or configuration failure.
pub fn lint_templates(
    templates: &[PathBuf],
    root: &ConfiningRoot,
    policy: &ComposePolicy,
) -> Result<NamedLintReport, ComposeError> {
    let mut reports = Vec::with_capacity(templates.len());
    let mut diagnostics = Vec::new();
    let mut findings = Vec::new();
    for template_path in templates {
        let request = ComposeRequest::file(template_path.clone(), root.clone(), policy.clone());
        let lint = crate::template_lint::lint_request_report(&request)?;
        reports.push(RenderCheckReport::StaticOnly {
            meta: RenderCheckMeta::for_request(&request, &lint.resolved_path)?,
            diagnostics: lint.diagnostics.clone(),
        });
        diagnostics.extend(lint.diagnostics);
        findings.extend(lint.findings);
    }
    let valid = !diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error);
    Ok(NamedLintReport {
        templates: reports,
        findings,
        valid,
        diagnostics,
    })
}

/// Outcome of a repository sweep, including configuration failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryLintOutcome {
    /// The sweep found no error diagnostics.
    #[serde(rename = "pass")]
    Passed,
    /// The sweep found error diagnostics.
    Failed,
    /// The sweep could not analyze its configured inputs.
    ConfigError,
}

impl RepositoryLintOutcome {
    /// Return the lowercase label used by repository lint reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "pass",
            Self::Failed => "failed",
            Self::ConfigError => "config_error",
        }
    }
}

/// Shared repository sweep payload, including the artifacts it has written.
#[derive(Debug, Serialize)]
pub struct RepositoryLintReport {
    /// Stable sweep command identifier.
    pub command_id: &'static str,
    /// Stable sweep target identifier.
    pub target: &'static str,
    /// Sweep outcome.
    pub outcome: RepositoryLintOutcome,
    /// Existing CLI-compatible process status.
    pub exit_status: i32,
    /// Pretty-printed raw template-contracts payload.
    pub stdout: String,
    /// Reserved sweep stderr text.
    pub stderr: &'static str,
    /// Existing template-contracts payload.
    pub raw_payload: Value,
    /// Diagnostics in the existing sweep schema.
    pub diagnostics: Vec<Value>,
    /// Findings in the existing sweep schema.
    pub findings: Vec<Value>,
    /// Number of findings.
    pub findings_count: usize,
    /// Written raw artifact path relative to the root.
    pub raw_artifact: &'static str,
    /// Written HTML report path relative to the root.
    pub report: &'static str,
}

/// Run the repository sweep and write both reported artifacts.
///
/// Configuration failures are returned as reports with the existing exit status 3.
///
/// # Errors
/// Returns a configuration error with `ERR_RENDER_WRITE` if artifact writing fails.
pub fn lint_repository_report(
    root: &Path,
    allowed_roots: &[ConfiningRoot],
) -> Result<RepositoryLintReport, ComposeError> {
    let (raw_payload, stdout, outcome, exit_status) =
        match lint_repository_templates(root, allowed_roots) {
            Ok(report) => {
                let status = if report.outcome == RepositoryLintOutcome::Passed {
                    0
                } else {
                    2
                };
                (report.payload, report.raw_json, report.outcome, status)
            }
            Err(error) => {
                let payload = configuration_payload(&error);
                let stdout = format!("{payload:#}");
                (payload, stdout, RepositoryLintOutcome::ConfigError, 3)
            }
        };
    let findings = raw_payload
        .pointer("/data/findings")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let diagnostics = raw_payload
        .get("diagnostics")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .cloned()
        .or_else(|| raw_payload.get("error").map(|error| vec![error.clone()]))
        .unwrap_or_default();
    let result = RepositoryLintReport {
        command_id: "template-contracts",
        target: "template-contracts",
        outcome,
        exit_status,
        stdout,
        stderr: "",
        raw_payload,
        diagnostics,
        findings_count: findings.len(),
        findings,
        raw_artifact: "reports/latest/sc-lint/raw/template-contracts.json",
        report: "reports/latest/sc-lint/index.html",
    };
    write_repository_lint_artifacts(root, &result)?;
    Ok(result)
}

fn configuration_payload(error: &ComposeError) -> Value {
    let mut message = error
        .code()
        .map_or_else(String::new, |code| format!("{}: ", code.as_str()));
    message.push_str(&error.to_string());
    crate::error::append_source_chain(&mut message, error);
    json!({
        "ok": false, "command": "template-contracts",
        "error": {"code": "CLI.CONFIG_ERROR", "kind": "configuration", "message": message},
        "data": {"status": "config_error", "findings": [], "context_backed_render": false},
        "diagnostics": [],
    })
}

fn write_repository_lint_artifacts(
    root: &Path,
    result: &RepositoryLintReport,
) -> Result<(), ComposeError> {
    let raw_path = root.join(result.raw_artifact);
    let report_path = root.join(result.report);
    std::fs::create_dir_all(raw_path.parent().expect("raw artifact has a parent"))
        .and_then(|()| std::fs::write(&raw_path, &result.stdout))
        .map_err(|error| report_write_error("raw", &raw_path, error))?;
    let payload = serde_json::to_value(result).map_err(|error| {
        ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            "serialize repository lint report",
        )
        .with_source(error)
    })?;
    std::fs::create_dir_all(report_path.parent().expect("report has a parent"))
        .and_then(|()| {
            std::fs::write(
                &report_path,
                render_repository_lint_report(result, &payload),
            )
        })
        .map_err(|error| report_write_error("HTML", &report_path, error))
}

fn report_write_error(kind: &str, path: &Path, error: std::io::Error) -> ComposeError {
    ConfigError::new(
        DiagnosticCode::ErrRenderWrite,
        crate::fill(WRITE_TEMPLATE_LINT, &[&kind, &path.display()]),
    )
    .with_source(error)
    .with_recovery_hint(crate::RecoveryHint::new(
        crate::RecoveryHintKind::InspectPath {
            path: path.to_path_buf(),
        },
    ))
    .into()
}

fn render_repository_lint_report(result: &RepositoryLintReport, payload: &Value) -> String {
    fn pretty(value: &impl Serialize) -> String {
        serde_json::to_string_pretty(value).unwrap_or_else(|_| String::from("null"))
    }

    fn escape(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
    }

    let command = result.command_id;
    let outcome = result.outcome.as_str();
    let count = result.findings_count;
    let raw_artifact = result.raw_artifact;
    crate::fill(
        DOCTYPE_HTML_HTML,
        &[
            &escape(command),
            &escape(command),
            &escape(outcome),
            &escape(outcome),
            &count,
            &escape(
                raw_artifact
                    .strip_prefix("reports/latest/sc-lint/")
                    .unwrap_or(raw_artifact),
            ),
            &escape(raw_artifact),
            &escape(&pretty(&result.diagnostics)),
            &escape(&pretty(&result.findings)),
            &escape(&pretty(payload)),
        ],
    )
}
