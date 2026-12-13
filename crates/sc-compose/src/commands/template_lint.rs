use std::fs;
use std::path::{Path, PathBuf};

use anyhow::anyhow;
use sc_composer::{
    ComposePolicy, ComposeRequest, ConfiningRoot, Diagnostic, DiagnosticCode, DiagnosticSeverity,
    JsonEscapeMode, expand_includes, is_json_template_path, resolve_json_escape_mode,
};
use serde_json::{Value, json};

use crate::CommandError;

pub(crate) fn lint_request(request: &ComposeRequest) -> Result<Vec<Diagnostic>, CommandError> {
    let resolved = sc_composer::resolve_template_path(request).map_err(CommandError::compose)?;
    let expanded =
        sc_composer::expand_includes(&resolved.resolved_path, &request.root, &request.policy)
            .map_err(CommandError::compose)?;

    let mode = template_json_escape_mode(
        &resolved.resolved_path,
        &expanded,
        request.policy.json_escape_mode,
    );
    let json_context = is_json_template_path(&resolved.resolved_path);

    Ok(expanded
        .source_texts
        .iter()
        .flat_map(|(path, source)| {
            let chain = expanded
                .include_chains
                .get(path)
                .cloned()
                .unwrap_or_default();
            analyze_template_source(path, source, mode, json_context, &chain)
        })
        .collect())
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
        sc_composer::template_scanner::next_jinja_variable_expression(source, search_start)
    {
        let expression = &source[span.expression_start..span.close];

        if let Some(chain_offset) = redundant_chain_offset(expression) {
            let source_offset = span.expression_start + chain_offset;
            let (line, column) = line_and_column(source, source_offset);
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
            && is_literal_quoted_scalar(source, span.open, span.close)
            && !matches!(expression.trim().chars().next(), Some('"' | '\''))
        {
            let (line, column) = line_and_column(source, span.open);
            let expression = expression.trim();
            let (severity, code, message) = if is_scalar_expression(expression) {
                match mode {
                    JsonEscapeMode::Legacy => (
                        DiagnosticSeverity::Warning,
                        DiagnosticCode::WarnJsonLegacyEscapeMode,
                        sc_composer::JSON_LEGACY_WARNING.to_owned(),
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

fn is_literal_quoted_scalar(source: &str, open_offset: usize, close_offset: usize) -> bool {
    let before = source[..open_offset]
        .chars()
        .rev()
        .find(|character| !character.is_whitespace());
    let after = source[close_offset + 2..]
        .chars()
        .find(|character| !character.is_whitespace());
    before == Some('"') && after == Some('"')
}

fn is_scalar_expression(expression: &str) -> bool {
    let expression = expression.trim();
    if expression.is_empty()
        || expression.starts_with('"')
        || expression.starts_with('\'')
        || expression.contains("{%")
        || expression.contains("{{")
    {
        return false;
    }
    let base = expression
        .split('|')
        .next()
        .and_then(|part| part.split_whitespace().next())
        .unwrap_or_default();
    base.split('.')
        .all(|part| !part.is_empty() && is_identifier(part))
}

fn is_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

/// Structured result for the repository-level template contract target.
#[derive(Debug)]
pub(crate) struct TemplateContractsReport {
    pub(crate) payload: Value,
    pub(crate) raw_json: String,
    pub(crate) exit_status: i32,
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
                "scope": template_contracts_scope(),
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
            exit_status: if self.error_count == 0 { 0 } else { 2 },
        }
    }
}

/// Scan every repository JSON template with the same source scanner used by
/// `validate --lint`. No external tools or duplicate parser are involved.
pub(crate) fn lint_repository_templates(
    root: &Path,
    roots: &sc_compose_config::EffectiveRoots,
    excluded_directories: &[PathBuf],
) -> Result<TemplateContractsReport, CommandError> {
    let templates =
        discover_repository_json_templates(root, excluded_directories).map_err(|error| {
            CommandError::usage_with_code(anyhow!(error), DiagnosticCode::ErrConfigRead)
        })?;
    let confining_root = ConfiningRoot::new(root).map_err(|error| {
        CommandError::usage_with_code(anyhow!(error), DiagnosticCode::ErrConfigMode)
    })?;
    let mut report = TemplateContractsAccumulator::default();

    for template in templates {
        report.record(lint_repository_template(&template, &confining_root, roots)?);
    }

    Ok(report.assemble())
}

fn lint_repository_template(
    template: &Path,
    confining_root: &ConfiningRoot,
    roots: &sc_compose_config::EffectiveRoots,
) -> Result<RepositoryTemplateLint, CommandError> {
    let policy = crate::config::confined_policy(ComposePolicy::default(), roots);
    let expanded =
        expand_includes(template, confining_root, &policy).map_err(CommandError::compose)?;
    let mode = template_json_escape_mode(template, &expanded, None);
    let mode_name = match mode {
        JsonEscapeMode::Auto => "auto",
        JsonEscapeMode::Legacy => "legacy",
    };
    let mut findings = Vec::new();
    let mut diagnostics = Vec::new();
    let mut error_count = 0;

    for (path, source) in &expanded.source_texts {
        let chain = expanded
            .include_chains
            .get(path)
            .cloned()
            .unwrap_or_default();
        for diagnostic in analyze_template_source(path, source, mode, true, &chain) {
            if diagnostic.severity == DiagnosticSeverity::Error {
                error_count += 1;
            }
            let diagnostic_code = diagnostic.code.as_str();
            let diagnostic_json = json!(diagnostic);
            diagnostics.push(diagnostic_json.clone());
            findings.push(json!({
                "template": path.to_string_lossy().replace('\\', "/"),
                "mode": mode_name,
                "location": {
                    "line": diagnostic.line,
                    "column": diagnostic.column,
                },
                "diagnostic": diagnostic_json,
                "diagnostic_code": diagnostic_code,
                "migration_recommendation": sc_composer::JSON_LEGACY_WARNING,
                "context_backed_render": false,
            }));
        }
    }

    if matches!(mode, JsonEscapeMode::Legacy) && findings.is_empty() {
        let diagnostic = Diagnostic::new(
            DiagnosticSeverity::Warning,
            DiagnosticCode::WarnJsonLegacyEscapeMode,
            sc_composer::JSON_LEGACY_WARNING,
        )
        .with_path(template.to_path_buf());
        let diagnostic_code = diagnostic.code.as_str();
        let diagnostic_json = json!(diagnostic);
        diagnostics.push(diagnostic_json.clone());
        findings.push(json!({
            "template": template.to_string_lossy().replace('\\', "/"),
            "mode": mode_name,
            "location": {"line": null, "column": null},
            "diagnostic": diagnostic_json,
            "diagnostic_code": diagnostic_code,
            "migration_recommendation": sc_composer::JSON_LEGACY_WARNING,
            "context_backed_render": false,
        }));
    }

    Ok(RepositoryTemplateLint {
        findings,
        diagnostics,
        error_count,
    })
}

fn template_json_escape_mode(
    template: &Path,
    expanded: &sc_composer::ExpandedTemplate,
    requested: Option<JsonEscapeMode>,
) -> JsonEscapeMode {
    let canonical_template = template
        .canonicalize()
        .unwrap_or_else(|_| template.to_path_buf());
    let declared = expanded.frontmatters.iter().find_map(|(path, passes)| {
        (path == template || path == &canonical_template)
            .then(|| {
                passes
                    .first()
                    .and_then(sc_composer::Frontmatter::json_escape_mode)
            })
            .flatten()
    });
    resolve_json_escape_mode(requested, declared)
}

/// Traverse the repository for JSON templates in the configured lint scope.
fn discover_repository_json_templates(
    root: &Path,
    excluded_directories: &[PathBuf],
) -> std::io::Result<Vec<PathBuf>> {
    let mut templates = Vec::new();
    visit_template_dir(
        root,
        &mut templates,
        root,
        if template_contracts_scope() == "production" {
            excluded_directories
        } else {
            &[]
        },
    )?;
    templates.sort();
    Ok(templates)
}

fn visit_template_dir(
    directory: &Path,
    templates: &mut Vec<PathBuf>,
    root: &Path,
    excluded_directories: &[PathBuf],
) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if matches!(name.as_ref(), ".git" | "target" | "reports" | ".sc")
                || excluded_directories
                    .iter()
                    .any(|excluded| path == root.join(excluded))
            {
                continue;
            }
            visit_template_dir(&path, templates, root, excluded_directories)?;
        } else if path.is_file() && is_json_template_path(&path) {
            templates.push(path);
        }
    }
    Ok(())
}

fn template_contracts_scope() -> &'static str {
    match std::env::var("SC_COMPOSE_TEMPLATE_CONTRACTS_SCOPE").as_deref() {
        Ok("production") => "production",
        _ => "all",
    }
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
        .is_some_and(is_identifier_character);
    let after_is_identifier = source[offset + identifier.len()..]
        .chars()
        .next()
        .is_some_and(is_identifier_character);
    !before_is_identifier && !after_is_identifier
}

fn is_identifier_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn skip_whitespace(source: &str, offset: usize) -> usize {
    source.len() - source[offset..].trim_start().len()
}

fn line_and_column(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(1, |line| line.chars().count() + 1);
    (line, column)
}

#[cfg(test)]
mod tests {
    #[test]
    fn skip_whitespace_preserves_utf8_byte_offsets() {
        for (source, offset, suffix) in [
            ("", 0, ""),
            ("x", 0, "x"),
            ("  \tend", 0, "end"),
            ("λ \u{2003}end", 2, "end"),
            ("λ\u{00a0}\n", 2, ""),
        ] {
            let found = super::skip_whitespace(source, offset);
            assert_eq!(
                &source[found..],
                suffix,
                "source={source:?} offset={offset}"
            );
        }
    }

    use super::{
        RepositoryTemplateLint, TemplateContractsAccumulator, lint_source, visit_template_dir,
    };
    use sc_composer::DiagnosticCode;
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
    fn ignores_similar_text_outside_a_variable_expression() {
        let diagnostics = lint_source(
            std::path::Path::new("template.md.j2"),
            "frontmatter_safe | yaml_safe\n{{ value | yaml_safe }}\n",
        );

        assert!(diagnostics.is_empty());
    }

    #[test]
    fn repository_traversal_excludes_intentional_negative_fixture_tree() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root");
        let mut templates = Vec::new();

        let descriptor: toml::Value = toml::from_str(
            &std::fs::read_to_string(root.join(".sc/sc-lint/targets/template-contracts.toml"))
                .unwrap(),
        )
        .unwrap();
        let exclusions: Vec<std::path::PathBuf> = descriptor["excluded_directories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().into())
            .collect();
        visit_template_dir(root, &mut templates, root, &exclusions)
            .expect("scan repository templates");

        assert!(!templates.iter().any(|path| {
            exclusions
                .iter()
                .any(|excluded| path.starts_with(root.join(excluded)))
        }));
        assert!(!templates.iter().any(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy() == "auto.json.j2")
        }));
        assert!(templates.iter().any(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(".json.j2"))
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
        assert_eq!(
            report.raw_json,
            serde_json::to_string_pretty(&report.payload).unwrap()
        );
        assert_eq!(report.exit_status, 2);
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
            sc_composer::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].severity,
            sc_composer::DiagnosticSeverity::Error
        );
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
                sc_composer::JsonEscapeMode::Auto,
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
            include_str!("../../../../tests/fixtures/json-scanner-parity.j2"),
            sc_composer::JsonEscapeMode::Legacy,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].severity,
            sc_composer::DiagnosticSeverity::Warning
        );
        assert_eq!(diagnostics[0].message, sc_composer::JSON_LEGACY_WARNING);
    }

    #[test]
    fn bare_json_placeholder_is_clean() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": {{ value }}}\n",
            sc_composer::JsonEscapeMode::Auto,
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
            sc_composer::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].severity,
            sc_composer::DiagnosticSeverity::Error
        );
        assert!(diagnostics[0].message.contains("incompatible with auto"));
    }

    #[test]
    fn ambiguous_json_placeholder_gets_a_warning_instead_of_being_skipped() {
        let diagnostics = super::analyze_template_source(
            std::path::Path::new("payload.json.j2"),
            "{\"value\": \"{{ value.foo[\\\"key\\\"] }}\"}\n",
            sc_composer::JsonEscapeMode::Auto,
            true,
            &[],
        );

        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].code,
            DiagnosticCode::WarnJsonQuotedPlaceholder
        );
        assert_eq!(
            diagnostics[0].severity,
            sc_composer::DiagnosticSeverity::Warning
        );
    }
}
