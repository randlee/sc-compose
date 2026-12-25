//! Template source linting and repository contract scans.

use std::path::{Path, PathBuf};

use crate::{
    ComposePolicy, ComposeRequest, ConfiningRoot, Diagnostic, DiagnosticSeverity, JsonEscapeMode,
    expand_includes, is_json_template_path,
};
use serde_json::{Value, json};

use crate::ComposeError;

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
    let mode = expanded
        .effective_json_escape_mode(request.policy.json_escape_mode, &[&resolved.resolved_path]);
    let (diagnostics, findings) = analyze_expanded(&expanded, mode, &resolved.resolved_path);
    Ok(RequestLintReport {
        resolved_path: resolved.resolved_path,
        diagnostics,
        findings,
    })
}

fn analyze_expanded(
    expanded: &crate::ExpandedTemplate,
    mode: JsonEscapeMode,
    root: &Path,
) -> (Vec<Diagnostic>, Vec<Value>) {
    let mut diagnostics = Vec::new();
    let mut findings = Vec::new();
    for (path, source) in &expanded.source_texts {
        let chain = expanded
            .include_chains
            .get(path)
            .cloned()
            .unwrap_or_default();
        for diagnostic in analyze_template_source(path, source, mode, root, &chain) {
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
        "diagnostic_code": diagnostic.code.wire(),
        "migration_recommendation": crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE.message(),
        "context_backed_render": false,
    })
}

#[cfg(test)]
fn lint_source(path: &Path, source: &str) -> Vec<Diagnostic> {
    analyze_template_source(path, source, JsonEscapeMode::Auto, path, &[])
}

/// Analyze one expanded template source with the shared composer scanner.
fn analyze_template_source(
    path: &Path,
    source: &str,
    mode: JsonEscapeMode,
    root: &Path,
    include_chain: &[PathBuf],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut search_start = 0;
    let json_context = is_json_template_path(root);
    let mut cdata = crate::renderer::escapes_markup(root).then(CdataScan::default);
    let located = |diagnostic: Diagnostic, offset| {
        let (line, column) = crate::template_scanner::line_column(source, offset);
        diagnostic
            .with_path(path)
            .with_location(line, column)
            .with_include_chain(include_chain.to_vec())
    };

    while let Some(span) =
        crate::template_scanner::next_jinja_variable_expression(source, search_start)
    {
        let expression = &source[span.expression_start..span.close];

        if let Some(chain_offset) = redundant_chain_offset(expression) {
            diagnostics.push(located(
                Diagnostic::new(
                    DiagnosticSeverity::Warning,
                    crate::codes::WARN_LINT_REDUNDANT_FILTER_CHAIN,
                    crate::codes::warn_lint_redundant_filter_chain().message(),
                ),
                span.expression_start + chain_offset,
            ));
        }

        if let Some(code) = cdata
            .as_mut()
            .and_then(|scan| scan.escaped_value(source, search_start, span))
        {
            diagnostics.push(located(
                Diagnostic::new(DiagnosticSeverity::Warning, code, code.message()),
                span.open,
            ));
        }

        if (json_context || is_json_template_path(path))
            && let Some(quoted) = crate::template_scanner::quoted_placeholder(source, span)
        {
            let expression = quoted.expression;
            let (severity, code, message) = if quoted.is_scalar {
                match mode {
                    JsonEscapeMode::Legacy => (
                        DiagnosticSeverity::Warning,
                        crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE,
                        crate::codes::warn_json_legacy_escape_mode()
                            .message()
                            .into_owned(),
                    ),
                    JsonEscapeMode::Auto => (
                        DiagnosticSeverity::Error,
                        crate::codes::ERR_JSON_MODE_CONTRACT,
                        crate::codes::err_json_mode_contract(expression)
                            .message()
                            .into_owned(),
                    ),
                }
            } else {
                (
                    DiagnosticSeverity::Warning,
                    crate::codes::WARN_JSON_QUOTED_PLACEHOLDER,
                    crate::codes::warn_json_quoted_placeholder(expression)
                        .message()
                        .into_owned(),
                )
            };
            diagnostics.push(located(Diagnostic::new(severity, code, message), span.open));
        }

        search_start = span.close + 2;
    }

    diagnostics
}

/// Tracks the CDATA section and `autoescape` state around each expression.
#[derive(Default)]
struct CdataScan {
    /// The warning for the open section; empty once reported or outside CDATA.
    section: Option<sc_error::Code>,
    /// Where that section ends; an opener before it is text of the section.
    section_end: usize,
    escaping_off: bool,
}

impl CdataScan {
    fn escaped_value(
        &mut self,
        source: &str,
        from: usize,
        span: crate::template_scanner::JinjaVariableExpressionSpan,
    ) -> Option<sc_error::Code> {
        let gap = &source[from..span.open];
        if let Some(at) = gap.rfind("autoescape") {
            self.escaping_off = gap[at..].starts_with("autoescape false");
        }
        while let Some(start) = source
            .get(from.max(self.section_end)..span.open)
            .and_then(|rest| rest.find("<![CDATA["))
            .map(|at| from.max(self.section_end) + at + 9)
        {
            let body = &source[start..];
            let body = &body[..body.find("]]>").unwrap_or(body.len())];
            self.section_end = start + body.len();
            let needed =
                crate::template_scanner::literal_text(body).any(|text| text.contains(['<', '&']));
            self.section = Some(if needed {
                crate::codes::WARN_LINT_CDATA_ESCAPED_VALUE
            } else {
                crate::codes::WARN_LINT_CDATA_UNNEEDED
            });
        }
        if self.section_end <= span.open {
            self.section = None;
        }
        if self.escaping_off || states_escaping(&source[span.expression_start..span.close]) {
            return None;
        }
        self.section.take()
    }
}

/// Whether the last filter gives safe text or says that escaping is intended.
fn states_escaping(expression: &str) -> bool {
    let filters = crate::template_scanner::split_top_level(expression, '|');
    filters.iter().skip(1).last().is_some_and(|filter| {
        matches!(
            filter.split(['(', '-']).next().unwrap_or_default().trim(),
            "cdata_escape"
                | "safe"
                | "tojson"
                | "xml_char_safe"
                | "frontmatter_safe"
                | "e"
                | "escape"
        )
    })
}

/// Structured result for the repository-level template contract target.
#[derive(Debug)]
pub struct TemplateContractsReport {
    /// Structured repository lint payload.
    pub payload: Value,
    /// Pretty-printed form of the structured payload.
    pub raw_json: String,
    /// Typed outcome; adapters choose their process status.
    pub outcome: crate::RepositoryLintOutcome,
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
                crate::RepositoryLintOutcome::Passed
            } else {
                crate::RepositoryLintOutcome::Failed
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
    let templates = discover_repository_json_templates(root)
        .map_err(|error| sc_error::Error::io(&error.path, error.source))?;
    let confining_root = ConfiningRoot::new(root)?;
    let mut report = TemplateContractsAccumulator::default();
    let mut policy = ComposePolicy::default();
    policy.allowed_roots.extend_from_slice(allowed_roots);

    for template in templates {
        lint_repository_template(&template, &confining_root, &policy, &mut report)?;
    }

    Ok(report.assemble())
}

fn lint_repository_template(
    template: &Path,
    confining_root: &ConfiningRoot,
    policy: &ComposePolicy,
    report: &mut TemplateContractsAccumulator,
) -> Result<(), ComposeError> {
    let expanded = expand_includes(template, confining_root, policy)?;
    let mode = template_json_escape_mode(template, &expanded);
    let (diagnostics, mut findings) = analyze_expanded(&expanded, mode, template);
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
            crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE,
            crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE.message(),
        )
        .with_path(template.to_path_buf());
        findings.push(lint_finding(template, mode, &diagnostic));
        diagnostics.push(json!(diagnostic));
    }

    report.template_count += 1;
    report.findings.extend(findings);
    report.diagnostics.extend(diagnostics);
    report.error_count += error_count;
    Ok(())
}

fn template_json_escape_mode(
    template: &Path,
    expanded: &crate::ExpandedTemplate,
) -> JsonEscapeMode {
    let canonical_template = template
        .canonicalize()
        .unwrap_or_else(|_| template.to_path_buf());
    expanded.effective_json_escape_mode(None, &[template, &canonical_template])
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
    use super::{TemplateContractsAccumulator, discover_repository_json_templates, lint_source};
    use crate::fs_fixture::temp_root;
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
            crate::codes::WARN_LINT_REDUNDANT_FILTER_CHAIN
        );
        assert_eq!(diagnostics[0].line, Some(2));
        assert_eq!(diagnostics[0].column, Some(19));
    }

    #[test]
    fn cdata_warnings_name_the_simplest_fix() {
        const ADD: &str = "WARN_LINT_CDATA_ESCAPED_VALUE";
        const DROP: &str = "WARN_LINT_CDATA_UNNEEDED";
        for (source, expected) in [
            ("<a><![CDATA[{{ v }}]]></a>", Some(DROP)),
            ("<a><![CDATA[{{ x }} {{ v }}]]></a>", Some(DROP)),
            ("<a><![CDATA[plain text only]]></a>", None),
            ("<a><![CDATA[run <b> {{ v }}]]></a>", Some(ADD)),
            ("<a><![CDATA[a & b {{ v | upper }}]]></a>", Some(ADD)),
            (
                "<a><![CDATA[{% if a < b %}{{ v }}{% endif %}]]></a>",
                Some(DROP),
            ),
            ("<a><![CDATA[{{ x | safe }} {{ v }}]]></a>", Some(DROP)),
            ("<a><![CDATA[{{ v | cdata_escape }}]]></a>", None),
            ("<a><![CDATA[{{ v | safe }}]]></a>", None),
            ("<a><![CDATA[{{ v | xml_char_safe }}]]></a>", None),
            ("<a><![CDATA[{{ v | frontmatter_safe }}]]></a>", None),
            ("<a><![CDATA[{{ v | escape }}]]></a>", None),
            ("<a><![CDATA[{{ v | safe | upper }}]]></a>", Some(DROP)),
            ("<a><![CDATA[{{ v | tojson(indent=2) }}]]></a>", None),
            ("<a><![CDATA[{{ v | e -}}]]></a>", None),
            ("<a><![CDATA[a < b]]>{{ v }}</a>", None),
            (
                "<a><![CDATA[{{ v }} <![CDATA[ a < b {{ x }}]]></a>",
                Some(ADD),
            ),
            ("<a><![CDATA[a <![CDATA[{{ v }}]]></a>", Some(ADD)),
            ("<a><![CDATA[a < b]]><![CDATA[{{ v }}]]></a>", Some(DROP)),
            (&"<![CDATA[{{ v }}".repeat(20_000), Some(ADD)),
            (
                "{% autoescape false %}<a><![CDATA[{{ v }}]]></a>{% endautoescape %}",
                None,
            ),
            (
                "{% autoescape false %}{{ x }}{% endautoescape %}<![CDATA[{{ v }}]]>",
                Some(DROP),
            ),
        ] {
            let codes = |path: &str| {
                lint_source(Path::new(path), source)
                    .into_iter()
                    .map(|d| d.code.wire())
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                codes("t.xml.j2"),
                expected.into_iter().collect::<Vec<_>>(),
                "{source}"
            );
            assert!(codes("t.md.j2").is_empty(), "{source}");
        }
    }

    #[test]
    fn finding_template_uses_normalized_display_path() {
        let path = Path::new(r"\\?\C:\templates\input.json.j2");
        let diagnostic = crate::Diagnostic::new(
            crate::DiagnosticSeverity::Warning,
            crate::codes::WARN_JSON_QUOTED_PLACEHOLDER,
            "quoted placeholder",
        );
        let finding = super::lint_finding(path, crate::JsonEscapeMode::Auto, &diagnostic);
        assert_eq!(finding["template"], json!(crate::to_forward_slash(path)));
        assert_eq!(finding["template"], "C:/templates/input.json.j2");
    }

    #[test]
    fn named_lint_retains_the_resolved_template_path() {
        let root = temp_root("named-lint-resolved-path");
        let path = root.join("source.md.j2");
        std::fs::write(&path, "plain template").unwrap();
        let report = crate::lint_templates(
            &[std::path::PathBuf::from("source.md.j2")],
            &crate::ConfiningRoot::new(&root).unwrap(),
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
        let report = TemplateContractsAccumulator {
            findings: vec![json!({"diagnostic_code": "ERR_JSON_MODE_CONTRACT"})],
            diagnostics: vec![json!({"code": "ERR_JSON_MODE_CONTRACT"})],
            error_count: 1,
            template_count: 1,
        };

        let report = report.assemble();
        assert_eq!(report.outcome, crate::RepositoryLintOutcome::Failed);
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
            std::path::Path::new("payload.json.j2"),
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Error);
        assert_eq!(diagnostics[0].code, crate::codes::ERR_JSON_MODE_CONTRACT);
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
                Path::new(path),
                &[],
            );

            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == crate::codes::ERR_JSON_MODE_CONTRACT),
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
            std::path::Path::new("payload.json.j2"),
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Warning);
        assert_eq!(
            diagnostics[0].code,
            crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE
        );
    }

    #[test]
    fn bare_json_placeholder_is_clean() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": {{ value }}}\n",
            crate::JsonEscapeMode::Auto,
            std::path::Path::new("payload.json.j2"),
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
            std::path::Path::new("payload.json.j2"),
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Error);
        assert_eq!(diagnostics[0].code, crate::codes::ERR_JSON_MODE_CONTRACT);
    }

    #[test]
    fn ambiguous_json_placeholder_gets_a_warning_instead_of_being_skipped() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": \"{{ value.foo[\\\"key\\\"] }}\"}\n",
            crate::JsonEscapeMode::Auto,
            std::path::Path::new("payload.json.j2"),
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].code,
            crate::codes::WARN_JSON_QUOTED_PLACEHOLDER
        );
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Warning);
    }
}
