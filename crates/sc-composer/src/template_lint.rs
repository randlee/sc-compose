//! Template source linting and repository contract scans.

use std::path::{Path, PathBuf};

use crate::{
    ComposePolicy, ComposeRequest, ConfiningRoot, Diagnostic, DiagnosticCode, DiagnosticSeverity,
    JsonEscapeMode, expand_includes, is_json_template_path, resolve_json_escape_mode,
};
use serde_json::{Value, json};

use crate::{ComposeError, ConfigError};

/// Analyze a request and its included template sources.
///
/// # Errors
/// Returns [`ComposeError`] when template resolution or include expansion fails.
pub fn lint_request(request: &ComposeRequest) -> Result<Vec<Diagnostic>, ComposeError> {
    Ok(lint_request_report(request)?.diagnostics)
}

/// Request analysis retains the findings projected from its effective mode.
pub(crate) struct RequestLintReport {
    pub resolved_path: PathBuf,
    pub diagnostics: Vec<Diagnostic>,
    pub findings: Vec<Value>,
}

pub(crate) fn lint_request_report(
    request: &ComposeRequest,
) -> Result<RequestLintReport, ComposeError> {
    let resolved = crate::resolve_template_path(request)?;
    let expanded = crate::expand_includes(&resolved.resolved_path, &request.root, &request.policy)?;
    let mode = effective_mode(
        &expanded,
        &[&resolved.resolved_path],
        request.policy.json_escape_mode,
    );
    let json_context = is_json_template_path(&resolved.resolved_path);
    let (diagnostics, findings) = analyze_expanded(&expanded, mode, json_context);
    Ok(RequestLintReport {
        resolved_path: resolved.resolved_path,
        diagnostics,
        findings,
    })
}

fn effective_mode(
    expanded: &crate::ExpandedTemplate,
    roots: &[&Path],
    requested: Option<JsonEscapeMode>,
) -> JsonEscapeMode {
    resolve_json_escape_mode(
        requested,
        expanded
            .root_passes(roots)
            .first()
            .and_then(crate::Frontmatter::json_escape_mode),
    )
}

fn analyze_expanded(
    expanded: &crate::ExpandedTemplate,
    mode: JsonEscapeMode,
    json_context: bool,
) -> (Vec<Diagnostic>, Vec<Value>) {
    let mut diagnostics = Vec::new();
    let mut findings = Vec::new();
    for (path, source) in &expanded.source_texts {
        let chain = expanded
            .include_chains
            .get(path)
            .cloned()
            .unwrap_or_default();
        for diagnostic in analyze_template_source(path, source, mode, json_context, &chain) {
            findings.push(lint_finding(path, mode, &diagnostic));
            diagnostics.push(diagnostic);
        }
    }
    (diagnostics, findings)
}

fn lint_finding(path: &Path, mode: JsonEscapeMode, diagnostic: &Diagnostic) -> Value {
    json!({
        "template": crate::to_forward_slash(path),
        "mode": mode,
        "location": {"line": diagnostic.line, "column": diagnostic.column},
        "diagnostic": diagnostic,
        "diagnostic_code": diagnostic.code.as_str(),
        "migration_recommendation": crate::JSON_LEGACY_WARNING,
        "context_backed_render": false,
    })
}

#[cfg(test)]
fn lint_source(path: &Path, source: &str) -> Vec<Diagnostic> {
    analyze_template_source(path, source, JsonEscapeMode::Auto, false, &[])
}

/// Analyze one expanded template source with the shared composer scanner.
fn analyze_template_source(
    path: &Path,
    source: &str,
    mode: JsonEscapeMode,
    json_context: bool,
    include_chain: &[PathBuf],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut search_start = 0;

    while let Some(span) =
        crate::template_scanner::next_jinja_variable_expression(source, search_start)
    {
        let expression = &source[span.expression_start..span.close];

        if let Some(chain_offset) = redundant_chain_offset(expression) {
            let source_offset = span.expression_start + chain_offset;
            let (line, column) = crate::template_scanner::line_column(source, source_offset);
            diagnostics.push(
                Diagnostic::new(
                    DiagnosticSeverity::Warning,
                    DiagnosticCode::WarnLintRedundantFilterChain,
                    "redundant filter chain `frontmatter_safe | yaml_safe`; recommendation: use `yaml_safe` alone",
                )
                .with_path(path)
                .with_location(line, column)
                .with_include_chain(include_chain.to_vec()),
            );
        }

        if (json_context || is_json_template_path(path))
            && let Some(quoted) = crate::template_scanner::quoted_placeholder(source, span)
        {
            let (line, column) = crate::template_scanner::line_column(source, span.open);
            let expression = quoted.expression;
            let (severity, code, message) = if quoted.is_scalar {
                match mode {
                    JsonEscapeMode::Legacy => (
                        DiagnosticSeverity::Warning,
                        DiagnosticCode::WarnJsonLegacyEscapeMode,
                        crate::JSON_LEGACY_WARNING.to_owned(),
                    ),
                    JsonEscapeMode::Auto => (
                        DiagnosticSeverity::Error,
                        DiagnosticCode::ErrJsonModeContract,
                        format!(
                            "quoted JSON placeholder `{expression}` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md"
                        ),
                    ),
                }
            } else {
                (
                    DiagnosticSeverity::Warning,
                    DiagnosticCode::WarnJsonQuotedPlaceholder,
                    format!(
                        "quoted JSON placeholder `{expression}` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field"
                    ),
                )
            };
            diagnostics.push(
                Diagnostic::new(severity, code, message)
                    .with_path(path)
                    .with_location(line, column)
                    .with_include_chain(include_chain.to_vec()),
            );
        }

        search_start = span.close + 2;
    }

    diagnostics
}

/// Outcome of the repository template contract scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateContractsOutcome {
    /// No error diagnostics were found.
    Passed,
    /// At least one error diagnostic was found.
    Failed,
}

/// Structured result for the repository-level template contract target.
#[derive(Debug)]
pub struct TemplateContractsReport {
    /// Structured repository lint payload.
    pub payload: Value,
    /// Pretty-printed form of the structured payload.
    pub raw_json: String,
    /// Typed outcome; adapters choose their process status.
    pub outcome: TemplateContractsOutcome,
}

/// Per-template analysis collected before repository report assembly.
struct RepositoryTemplateLint {
    findings: Vec<Value>,
    diagnostics: Vec<Value>,
    error_count: usize,
}

/// Private report accumulator that preserves the template-contracts envelope.
#[derive(Default)]
struct TemplateContractsAccumulator {
    findings: Vec<Value>,
    diagnostics: Vec<Value>,
    template_count: usize,
    error_count: usize,
}

impl TemplateContractsAccumulator {
    fn record(&mut self, template: RepositoryTemplateLint) {
        self.template_count += 1;
        self.findings.extend(template.findings);
        self.diagnostics.extend(template.diagnostics);
        self.error_count += template.error_count;
    }

    fn assemble(self) -> TemplateContractsReport {
        let payload = json!({
            "ok": self.error_count == 0,
            "command": "template-contracts",
            "data": {
                "status": if self.error_count == 0 { "pass" } else { "fail" },
                "scope": "all",
                "templates_scanned": self.template_count,
                "context_backed_render": false,
                "findings": self.findings,
                "diagnostics": self.diagnostics,
            },
            "diagnostics": self.diagnostics,
        });
        let raw_json = format!("{payload:#}");
        TemplateContractsReport {
            payload,
            raw_json,
            outcome: if self.error_count == 0 {
                TemplateContractsOutcome::Passed
            } else {
                TemplateContractsOutcome::Failed
            },
        }
    }
}

/// Scan every repository JSON template with the same source scanner used by
/// `validate --lint`. No external tools or duplicate parser are involved.
/// Scan repository JSON templates using the request source analyzer.
///
/// # Errors
/// Returns [`ComposeError`] for directory traversal, confinement, or include failures.
pub fn lint_repository_templates(
    root: &Path,
    allowed_roots: &[crate::ConfiningRoot],
) -> Result<TemplateContractsReport, ComposeError> {
    let templates = discover_repository_json_templates(root).map_err(|error| {
        ConfigError::new(
            DiagnosticCode::ErrConfigRead,
            format!("failed to scan templates in {}", error.path.display()),
        )
        .with_source(error.source)
    })?;
    let confining_root = ConfiningRoot::new(root).map_err(|error| {
        ConfigError::new(DiagnosticCode::ErrConfigMode, error.to_string()).with_source(error)
    })?;
    let mut report = TemplateContractsAccumulator::default();
    let mut policy = ComposePolicy::default();
    policy.allowed_roots.extend_from_slice(allowed_roots);

    for template in templates {
        report.record(lint_repository_template(
            &template,
            &confining_root,
            &policy,
        )?);
    }

    Ok(report.assemble())
}

fn lint_repository_template(
    template: &Path,
    confining_root: &ConfiningRoot,
    policy: &ComposePolicy,
) -> Result<RepositoryTemplateLint, ComposeError> {
    let expanded = expand_includes(template, confining_root, policy)?;
    let mode = template_json_escape_mode(template, &expanded);
    let (diagnostics, mut findings) = analyze_expanded(&expanded, mode, true);
    let error_count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
        .count();
    let mut diagnostics = diagnostics
        .into_iter()
        .map(|diagnostic| json!(diagnostic))
        .collect::<Vec<_>>();

    if matches!(mode, JsonEscapeMode::Legacy) && findings.is_empty() {
        let diagnostic = Diagnostic::new(
            DiagnosticSeverity::Warning,
            DiagnosticCode::WarnJsonLegacyEscapeMode,
            crate::JSON_LEGACY_WARNING,
        )
        .with_path(template.to_path_buf());
        findings.push(lint_finding(template, mode, &diagnostic));
        diagnostics.push(json!(diagnostic));
    }

    Ok(RepositoryTemplateLint {
        findings,
        diagnostics,
        error_count,
    })
}

fn template_json_escape_mode(
    template: &Path,
    expanded: &crate::ExpandedTemplate,
) -> JsonEscapeMode {
    let canonical_template = template
        .canonicalize()
        .unwrap_or_else(|_| template.to_path_buf());
    effective_mode(expanded, &[template, &canonical_template], None)
}

/// Traverse the repository for JSON templates.
fn discover_repository_json_templates(
    root: &Path,
) -> Result<Vec<PathBuf>, crate::template_walk::ScanError> {
    crate::template_walk::discover(
        root,
        &|path| path.is_file() && is_json_template_path(path),
        crate::template_walk::Scope::Lint,
    )
}

fn redundant_chain_offset(expression: &str) -> Option<usize> {
    let mut search_start = 0;
    while let Some(relative_offset) = expression[search_start..].find("frontmatter_safe") {
        let frontmatter_offset = search_start + relative_offset;
        if !is_identifier_boundary(expression, frontmatter_offset, "frontmatter_safe") {
            search_start = frontmatter_offset + "frontmatter_safe".len();
            continue;
        }

        let after_frontmatter =
            skip_whitespace(expression, frontmatter_offset + "frontmatter_safe".len());
        if expression.as_bytes().get(after_frontmatter) != Some(&b'|') {
            search_start = frontmatter_offset + "frontmatter_safe".len();
            continue;
        }

        let yaml_offset = skip_whitespace(expression, after_frontmatter + 1);
        if is_identifier_boundary(expression, yaml_offset, "yaml_safe") {
            return Some(frontmatter_offset);
        }
        search_start = frontmatter_offset + "frontmatter_safe".len();
    }
    None
}

fn is_identifier_boundary(source: &str, offset: usize, identifier: &str) -> bool {
    let Some(candidate) = source.get(offset..offset + identifier.len()) else {
        return false;
    };
    if candidate != identifier {
        return false;
    }

    let before_is_identifier = source[..offset]
        .chars()
        .next_back()
        .is_some_and(crate::template_scanner::is_identifier_char);
    let after_is_identifier = source[offset + identifier.len()..]
        .chars()
        .next()
        .is_some_and(crate::template_scanner::is_identifier_char);
    !before_is_identifier && !after_is_identifier
}

fn skip_whitespace(source: &str, mut offset: usize) -> usize {
    while source[offset..]
        .chars()
        .next()
        .is_some_and(char::is_whitespace)
    {
        offset += source[offset..].chars().next().map_or(0, char::len_utf8);
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::{
        RepositoryTemplateLint, TemplateContractsAccumulator, discover_repository_json_templates,
        lint_source,
    };
    use crate::DiagnosticCode;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn finds_redundant_chain_with_source_location() {
        let diagnostics = lint_source(
            std::path::Path::new("template.md.j2"),
            "title: static\nvalue: {{ value | frontmatter_safe | yaml_safe }}\n",
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].code,
            DiagnosticCode::WarnLintRedundantFilterChain
        );
        assert_eq!(diagnostics[0].line, Some(2));
        assert_eq!(diagnostics[0].column, Some(19));
    }

    #[test]
    fn finding_template_uses_normalized_display_path() {
        let path = Path::new(r"\\?\C:\templates\input.json.j2");
        let diagnostic = crate::Diagnostic::new(
            crate::DiagnosticSeverity::Warning,
            DiagnosticCode::WarnJsonQuotedPlaceholder,
            "quoted placeholder",
        );
        let finding = super::lint_finding(path, crate::JsonEscapeMode::Auto, &diagnostic);
        assert_eq!(finding["template"], json!(crate::to_forward_slash(path)));
        assert_eq!(finding["template"], "C:/templates/input.json.j2");
    }

    #[test]
    fn named_lint_retains_the_resolved_template_path() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("source.md.j2");
        std::fs::write(&path, "plain template").unwrap();
        let report = crate::lint_templates(
            &[std::path::PathBuf::from("source.md.j2")],
            &crate::ConfiningRoot::new(root.path()).unwrap(),
            &crate::ComposePolicy::default(),
        )
        .unwrap();
        let serialized = serde_json::to_value(&report).unwrap();
        assert_eq!(
            serialized["templates"][0]["template"],
            serde_json::json!(path.canonicalize().unwrap())
        );
    }

    #[test]
    fn ignores_similar_text_outside_a_variable_expression() {
        let diagnostics = lint_source(
            std::path::Path::new("template.md.j2"),
            "frontmatter_safe | yaml_safe\n{{ value | yaml_safe }}\n",
        );

        assert!(diagnostics.is_empty());
    }

    #[test]
    fn repository_traversal_includes_nested_json_templates() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root");
        let templates =
            discover_repository_json_templates(root).expect("scan repository templates");

        assert!(templates.iter().any(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(".json.j2"))
        }));
        assert!(!templates.iter().any(|path| {
            path.components()
                .any(|component| component.as_os_str() == ".sc")
        }));
    }

    #[test]
    fn report_assembly_preserves_template_contracts_envelope() {
        let mut report = TemplateContractsAccumulator::default();
        report.record(RepositoryTemplateLint {
            findings: vec![json!({"diagnostic_code": "ERR_JSON_MODE_CONTRACT"})],
            diagnostics: vec![json!({"code": "ERR_JSON_MODE_CONTRACT"})],
            error_count: 1,
        });

        let report = report.assemble();
        assert_eq!(report.outcome, super::TemplateContractsOutcome::Failed);
        assert_eq!(report.payload["ok"], false);
        assert_eq!(report.payload["command"], "template-contracts");
        assert_eq!(report.payload["data"]["status"], "fail");
        assert_eq!(report.payload["data"]["templates_scanned"], 1);
        assert_eq!(
            report.payload["diagnostics"],
            report.payload["data"]["diagnostics"]
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&report.raw_json).expect("serialized report"),
            report.payload
        );
    }

    #[test]
    fn finds_auto_mode_quoted_json_scalar_with_location() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": \"{{ value }}\"}\n",
            crate::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Error);
        assert_eq!(diagnostics[0].code, DiagnosticCode::ErrJsonModeContract);
        assert_eq!(diagnostics[0].line, Some(1));
        assert_eq!(diagnostics[0].column, Some(12));
    }

    #[test]
    fn source_analysis_uses_shared_json_path_detector() {
        for path in ["payload.JSON.j2", "payload.json.J2", "payload.json.j2.j2"] {
            let diagnostics = super::analyze_template_source(
                Path::new(path),
                "{\"value\": \"{{ value }}\"}\n",
                crate::JsonEscapeMode::Auto,
                false,
                &[],
            );

            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == DiagnosticCode::ErrJsonModeContract),
                "template lint misclassified {path}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn source_analysis_uses_shared_scanner_for_comments_and_jinja_literals() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            include_str!("../../../tests/fixtures/json-scanner-parity.j2"),
            crate::JsonEscapeMode::Legacy,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Warning);
        assert_eq!(
            diagnostics[0].code,
            crate::DiagnosticCode::WarnJsonLegacyEscapeMode
        );
    }

    #[test]
    fn bare_json_placeholder_is_clean() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": {{ value }}}\n",
            crate::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert!(diagnostics.is_empty());
    }

    #[test]
    fn filtered_json_placeholder_is_a_conservative_finding() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": \"{{ value | upper }}\"}\n",
            crate::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Error);
        assert_eq!(
            diagnostics[0].code,
            crate::DiagnosticCode::ErrJsonModeContract
        );
    }

    #[test]
    fn ambiguous_json_placeholder_gets_a_warning_instead_of_being_skipped() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": \"{{ value.foo[\\\"key\\\"] }}\"}\n",
            crate::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].code,
            DiagnosticCode::WarnJsonQuotedPlaceholder
        );
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Warning);
    }
}
