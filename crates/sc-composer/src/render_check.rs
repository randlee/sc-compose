//! Format-aware checks that must complete before rendered output is emitted.

use crate::messages::{AFTER_RENDER_PASS, EXPLICIT_CALLER_VALUES};
use std::collections::BTreeMap;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::details::ErrorExt;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::renderer::{JsonEscapeMode, resolve_json_escape_mode};
use crate::types::ComposeRequest;
use crate::{is_json_template_path, parse_template_document};

/// Check composed output using the request contract and preserve failing-pass context.
///
/// JSON is always checked. Other formats are checked when `check_render` is true.
///
/// # Errors
/// Returns the typed metadata read failure, or a validation error retaining the output-check source.
pub fn check_composed_output(
    request: &ComposeRequest,
    result: &crate::ComposeResult,
    check_render: bool,
) -> Result<CheckedOutput, crate::ComposeError> {
    let path = &result.resolve_result.resolved_path;
    let meta = RenderCheckMeta::for_request(request, path)?;
    let checked = if check_render || meta.output_format() == OutputFormat::Json {
        check_rendered_output_with_meta(meta, &result.rendered_text)
    } else {
        check_rendered_output(OutputFormat::Text, path, &result.rendered_text)
    };
    checked.map_err(|error| {
        let error = error.with_failing_pass(result.failing_pass);
        let diagnostics = error.diagnostics.clone();
        error
            .into_error()
            .with_class(crate::codes::VALIDATION)
            .with_detail(crate::ValidationDiagnostics(diagnostics))
    })
}

/// Maximum supported number of nested JSON objects and arrays.
///
/// Keeps parsing, value destruction and append serialization within the
/// bounded recursion supported by the JSON parser.
pub const MAX_JSON_NESTING_DEPTH: usize = 127;

/// Output formats understood by the checked-render contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// A complete JSON document is required.
    Json,
    /// A text format whose semantics are unchanged by this checker.
    Text,
}

impl OutputFormat {
    /// Infer the output format from a template path.
    #[must_use]
    pub fn from_template_path(path: &Path) -> Self {
        if is_json_template_path(path) {
            Self::Json
        } else {
            Self::Text
        }
    }
}

/// Metadata identifying the template and effective rendering contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RenderCheckMeta {
    /// Template path used for the check.
    template: PathBuf,
    /// Effective output format for the check.
    output_format: OutputFormat,
    /// Effective JSON interpolation mode, when applicable.
    json_escape_mode: Option<JsonEscapeMode>,
}

impl RenderCheckMeta {
    /// Build metadata for a template path with no explicit mode override.
    #[must_use]
    pub fn for_template(template: impl Into<PathBuf>) -> Self {
        let template = template.into();
        let output_format = OutputFormat::from_template_path(&template);
        Self::for_template_with_format(template, output_format)
    }

    /// Build the metadata a composed render is checked against: the output
    /// format from the resolved template path and, for JSON, the request's
    /// mode override over the template's declared mode.
    ///
    /// This is the one checked-render contract shared by the CLI and the
    /// language adapters.
    /// # Errors
    /// Returns `ERR_CONFIG_READ` with the native cause when JSON template metadata is unreadable.
    pub fn for_request(
        request: &ComposeRequest,
        template: &Path,
    ) -> Result<Self, crate::ComposeError> {
        let meta = Self::for_template(template);
        let mode = if meta.output_format == OutputFormat::Json {
            let source = std::fs::read_to_string(template).map_err(|error| {
                sc_error::Error::io(template, error).with_recovery_hint(crate::RecoveryHint::new(
                    crate::RecoveryHintKind::InspectPath {
                        path: template.to_owned(),
                    },
                ))
            })?;
            Some(resolve_json_escape_mode(
                request.policy.json_escape_mode,
                declared_json_escape_mode(&source),
            ))
        } else {
            None
        };
        Ok(meta.with_json_escape_mode(mode))
    }

    /// Build metadata with an explicitly supplied output format.
    ///
    /// The format is part of the caller's render contract. It is deliberately
    /// not inferred from `template`, because catalog-backed callers may retain
    /// a format that intentionally differs from the current path extension.
    #[must_use]
    pub fn for_template_with_format(
        template: impl Into<PathBuf>,
        output_format: OutputFormat,
    ) -> Self {
        Self {
            template: template.into(),
            output_format,
            json_escape_mode: None,
        }
    }

    /// Return the template path associated with this check.
    #[must_use]
    pub fn template(&self) -> &Path {
        &self.template
    }

    /// Return the effective output format used by the checker.
    #[must_use]
    pub const fn output_format(&self) -> OutputFormat {
        self.output_format
    }

    /// Return the effective JSON interpolation mode, when one was supplied.
    #[must_use]
    pub const fn json_escape_mode(&self) -> Option<JsonEscapeMode> {
        self.json_escape_mode
    }

    /// Set the effective JSON mode for this report.
    #[must_use]
    pub fn with_json_escape_mode(mut self, mode: Option<JsonEscapeMode>) -> Self {
        self.json_escape_mode = mode;
        self
    }
}

fn declared_json_escape_mode(source: &str) -> Option<JsonEscapeMode> {
    let parsed = parse_template_document(source).ok()?;
    parsed.frontmatter()?.json_escape_mode()
}

/// A summary of the exact context used for a checked render.
pub type ContextSummary = String;

/// Machine-readable result states for static and context-specific checks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RenderCheckReport {
    /// Static validation completed without claiming a rendered output.
    StaticOnly {
        /// Template and mode metadata.
        #[serde(flatten)]
        meta: RenderCheckMeta,
        /// Diagnostics from static validation.
        diagnostics: Vec<Diagnostic>,
    },
    /// Static contract validation failed before rendering.
    ContractInvalid {
        /// Template and mode metadata.
        #[serde(flatten)]
        meta: RenderCheckMeta,
        /// Diagnostics explaining the contract failure.
        diagnostics: Vec<Diagnostic>,
    },
    /// Rendering needs a caller context that was not supplied or was incomplete.
    ContextRequired {
        /// Template and mode metadata.
        #[serde(flatten)]
        meta: RenderCheckMeta,
        /// Diagnostics explaining the missing context.
        diagnostics: Vec<Diagnostic>,
    },
    /// Rendering completed but the output failed its format check.
    RenderInvalid {
        /// Template and mode metadata.
        #[serde(flatten)]
        meta: RenderCheckMeta,
        /// Diagnostics explaining why emission was refused.
        diagnostics: Vec<Diagnostic>,
    },
    /// Rendering completed and the exact output passed its format check.
    RenderChecked {
        /// Template and mode metadata.
        #[serde(flatten)]
        meta: RenderCheckMeta,
        /// Redacted summary of the exact context used.
        checked_context: ContextSummary,
        /// Advisory diagnostics collected during the check.
        diagnostics: Vec<Diagnostic>,
    },
}

impl RenderCheckReport {
    /// Return the stable state name used by the JSON and adapter surfaces.
    #[must_use]
    pub const fn state(&self) -> &'static str {
        match self {
            Self::StaticOnly { .. } => "static_only",
            Self::ContractInvalid { .. } => "contract_invalid",
            Self::ContextRequired { .. } => "context_required",
            Self::RenderInvalid { .. } => "render_invalid",
            Self::RenderChecked { .. } => "render_checked",
        }
    }

    /// Return the report diagnostics without exposing a mutable internal state.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        match self {
            Self::StaticOnly { diagnostics, .. }
            | Self::ContractInvalid { diagnostics, .. }
            | Self::ContextRequired { diagnostics, .. }
            | Self::RenderInvalid { diagnostics, .. }
            | Self::RenderChecked { diagnostics, .. } => diagnostics,
        }
    }

    /// Return whether this report authorizes output emission.
    #[must_use]
    pub const fn permits_emission(&self) -> bool {
        matches!(self, Self::RenderChecked { .. })
    }
}

/// Output that passed the format checker and is safe to emit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedOutput {
    body: String,
    /// Template and mode metadata for this checked output.
    meta: RenderCheckMeta,
}

impl CheckedOutput {
    /// Borrow the checked body without allowing callers to bypass the check.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Borrow the immutable metadata captured when this output was checked.
    #[must_use]
    pub const fn meta(&self) -> &RenderCheckMeta {
        &self.meta
    }

    /// Emit the checked body to a writer.
    ///
    /// Only a [`CheckedOutput`] can call this method, keeping parser failures
    /// out of the emission path.
    ///
    /// # Errors
    ///
    /// Returns the writer's I/O error when the output cannot be written in
    /// full.
    pub fn emit<W: Write>(&self, mut writer: W) -> std::io::Result<()> {
        writer.write_all(self.body.as_bytes())
    }
}

/// Typed failure returned by [`check_rendered_output`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OutputCheckError {
    /// Machine-readable reason for the rejection.
    pub reason: OutputCheckReason,
    /// Redacted diagnostics suitable for CLI or adapter output.
    pub diagnostics: Vec<Diagnostic>,
}

impl sc_error::Detail for OutputCheckError {
    fn field(&self) -> (&'static str, sc_error::Field) {
        use sc_error::Field;
        let diagnostics = crate::ValidationDiagnostics(self.diagnostics.clone())
            .field()
            .1;
        let mut fields = vec![("diagnostics".into(), diagnostics)];
        if let OutputCheckReason::JsonDepthLimit {
            line,
            column,
            byte_offset,
            ..
        } = self.reason
        {
            fields.extend([
                ("line".into(), Field::UInt(line as u64)),
                ("column".into(), Field::UInt(column as u64)),
                ("byte_offset".into(), Field::UInt(byte_offset as u64)),
            ]);
        }
        ("output_check", Field::Object(fields))
    }
}

impl OutputCheckError {
    /// Attach the pass whose final output was rejected, when rendering used
    /// stacked passes. The parser location remains the authoritative source
    /// location; this context identifies which pass produced that body.
    #[must_use]
    pub fn with_failing_pass(mut self, pass_number: Option<u8>) -> Self {
        if let Some(pass_number) = pass_number {
            for diagnostic in &mut self.diagnostics {
                diagnostic.message =
                    sc_error::fill(AFTER_RENDER_PASS, &[&diagnostic.message, &pass_number]);
            }
        }
        self
    }
}

impl fmt::Display for OutputCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("rendered output failed the checked-render contract")
    }
}

impl std::error::Error for OutputCheckError {}

impl OutputCheckError {
    /// Convert this rejection to the shared error while retaining its path,
    /// location, typed diagnostics, and complete source.
    #[must_use]
    pub fn into_error(self) -> sc_error::Error {
        let error = self;
        let mut shared = match error.diagnostics.first() {
            Some(diagnostic) => {
                let mut shared = sc_error::Error::from_code(diagnostic.code, &diagnostic.message)
                    .with_message(&diagnostic.message);
                if let Some(path) = &diagnostic.path {
                    shared = shared.with_field("path", path.as_path());
                }
                shared.with_detail(crate::RenderLocation {
                    template_name: None,
                    line: diagnostic.line,
                    column: diagnostic.column,
                    line_text: None,
                    source: diagnostic
                        .path
                        .as_ref()
                        .zip(diagnostic.line)
                        .map(|(path, line)| crate::SourceLocation {
                            path: path.clone(),
                            line,
                            include_chain: diagnostic.include_chain.clone(),
                        }),
                    pass_input_path: diagnostic.path.clone(),
                    pass: None,
                })
            }
            None => sc_error::Error::internal("checked-render rejection carries no diagnostic"),
        };
        shared = shared.with_detail(error.clone());
        shared.with_source(error)
    }
}

/// Stable reason for a checked-render failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputCheckReason {
    /// JSON parsing failed at the reported location.
    InvalidJson {
        /// One-based source line.
        line: usize,
        /// One-based source column.
        column: usize,
        /// Zero-based byte offset.
        byte_offset: usize,
    },
    /// JSON nesting exceeded the supported resource limit.
    JsonDepthLimit {
        /// Maximum supported number of nested objects and arrays.
        limit: usize,
        /// One-based source line.
        line: usize,
        /// One-based source column.
        column: usize,
        /// Zero-based byte offset of the excessive opening container.
        byte_offset: usize,
    },
}

/// Check a complete rendered body before it reaches stdout or a file.
///
/// JSON is parsed as a complete document. Other formats are currently a
/// deliberate no-op and still return a checked value so their existing output
/// behavior remains unchanged.
///
/// # Errors
///
/// Returns [`OutputCheckError`] when a JSON body is not one complete valid JSON
/// document or exceeds [`MAX_JSON_NESTING_DEPTH`]. The error includes a stable
/// diagnostic location and never echoes rendered values.
pub fn check_rendered_output(
    format: OutputFormat,
    template: &Path,
    rendered: &str,
) -> Result<CheckedOutput, OutputCheckError> {
    let meta = RenderCheckMeta::for_template_with_format(template, format);
    check_rendered_output_with_meta(meta, rendered)
}

/// Check a complete rendered body with caller-owned metadata.
///
/// This is the metadata-preserving form for catalog-backed callers that
/// resolve output format and interpolation mode before rendering. The
/// metadata is moved into the returned [`CheckedOutput`], so it cannot be
/// changed after validation.
///
/// # Errors
///
/// Returns [`OutputCheckError`] when a JSON body is not one complete valid JSON
/// document or exceeds [`MAX_JSON_NESTING_DEPTH`]. The error includes a stable
/// diagnostic location and never echoes rendered values.
pub fn check_rendered_output_with_meta(
    meta: RenderCheckMeta,
    rendered: &str,
) -> Result<CheckedOutput, OutputCheckError> {
    if meta.output_format == OutputFormat::Json {
        // RawValue validates JSON grammar without converting number lexemes to f64.
        // Its iterative parser is paired with our explicit nesting bound below.
        let parse_error = serde_json::from_str::<&serde_json::value::RawValue>(rendered).err();
        let syntax_offset = parse_error
            .as_ref()
            .map(|error| byte_offset_at(rendered, error.line(), error.column(), error.classify()));
        // Preserve the first failure: an earlier syntax error remains malformed,
        // while exceeding the supported depth is reported before later failures.
        if let Some(byte_offset) = excessive_json_depth(rendered, MAX_JSON_NESTING_DEPTH)
            && syntax_offset.is_none_or(|offset| byte_offset <= offset)
        {
            let prefix = &rendered[..byte_offset];
            let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
            let column = prefix.rsplit('\n').next().map_or(0, str::len) + 1;
            return Err(OutputCheckError {
                reason: OutputCheckReason::JsonDepthLimit {
                    limit: MAX_JSON_NESTING_DEPTH,
                    line,
                    column,
                    byte_offset,
                },
                diagnostics: vec![
                    Diagnostic::new(
                        DiagnosticSeverity::Error,
                        crate::codes::ERR_RENDER_JSON_DEPTH_LIMIT,
                        crate::codes::err_render_json_depth_limit(
                            MAX_JSON_NESTING_DEPTH,
                            line,
                            column,
                            byte_offset,
                        )
                        .message(),
                    )
                    .with_path(&meta.template)
                    .with_location(line, column),
                ],
            });
        }
        if let Some(error) = parse_error {
            let line = error.line();
            let column = error.column();
            let byte_offset = byte_offset_at(rendered, line, column, error.classify());

            let diagnostic = Diagnostic::new(
                DiagnosticSeverity::Error,
                crate::codes::ERR_RENDER_JSON_MALFORMED,
                format!("rendered JSON is invalid at line {line}, column {column}, byte offset {byte_offset}"),
            )
            .with_path(&meta.template)
            .with_location(line, column);
            return Err(OutputCheckError {
                reason: OutputCheckReason::InvalidJson {
                    line,
                    column,
                    byte_offset,
                },
                diagnostics: vec![diagnostic],
            });
        }
    }
    Ok(CheckedOutput {
        body: rendered.to_owned(),
        meta,
    })
}

// Identify the depth boundary without allocating a container stack. Braces
// inside JSON strings (including escaped quotes) are data, not nesting.
pub(crate) fn excessive_json_depth(text: &str, maximum: usize) -> Option<usize> {
    crate::nesting::Nesting::default().excessive_depth(text, maximum, crate::nesting::Syntax::Json)
}

fn byte_offset_at(
    text: &str,
    line: usize,
    column: usize,
    category: serde_json::error::Category,
) -> usize {
    let line_start = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum::<usize>();
    // serde_json derives its column from byte indices. For a syntax error it
    // has already consumed the offending byte, making the public column
    // one-based. EOF is reported at the byte position immediately after the
    // final input byte, so it must not be decremented.
    let byte_offset_in_line = match category {
        serde_json::error::Category::Eof => column,
        serde_json::error::Category::Io
        | serde_json::error::Category::Syntax
        | serde_json::error::Category::Data => column.saturating_sub(1),
    };
    let mut byte_offset = line_start
        .saturating_add(byte_offset_in_line)
        .min(text.len());
    while byte_offset < text.len() && !text.is_char_boundary(byte_offset) {
        byte_offset += 1;
    }
    byte_offset
}

/// Summarize variable provenance without including its values.
#[must_use]
pub fn context_summary(
    variable_sources: &BTreeMap<crate::VariableName, crate::VariableSource>,
) -> String {
    let mut explicit = Vec::new();
    let mut environment = Vec::new();
    let mut template_pack_defaults = Vec::new();
    let mut root_defaults = Vec::new();
    let mut included_defaults = Vec::new();

    for (name, source) in variable_sources {
        match source {
            crate::VariableSource::ExplicitInput => explicit.push(name.to_string()),
            crate::VariableSource::Environment => environment.push(name.to_string()),
            crate::VariableSource::TemplateInputDefault => {
                template_pack_defaults.push(name.to_string());
            }
            crate::VariableSource::FrontmatterDefault => root_defaults.push(name.to_string()),
            crate::VariableSource::IncludedDefault => {
                included_defaults.push(name.to_string());
            }
            crate::VariableSource::Builtin => {}
        }
    }

    sc_error::fill(
        EXPLICIT_CALLER_VALUES,
        &[
            &explicit.len(),
            &format_context_names(&explicit),
            &environment.len(),
            &format_context_names(&environment),
            &template_pack_defaults.len(),
            &format_context_names(&template_pack_defaults),
            &root_defaults.len(),
            &format_context_names(&root_defaults),
            &included_defaults.len(),
            &format_context_names(&included_defaults),
        ],
    )
}

fn format_context_names(names: &[String]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!(" ({})", names.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        OutputFormat, RenderCheckMeta, RenderCheckReport, check_rendered_output,
        check_rendered_output_with_meta,
    };

    #[test]
    fn malformed_json_diagnostic_keeps_the_exact_message() {
        let error =
            check_rendered_output(OutputFormat::Json, Path::new("message.json"), "{").unwrap_err();
        assert_eq!(
            error.diagnostics[0].message,
            "rendered JSON is invalid at line 1, column 1, byte offset 1"
        );
    }

    #[test]
    fn composed_output_failure_retains_typed_detail_and_source() {
        use std::error::Error as _;
        let root = tempfile::tempdir().unwrap();
        let template = root.path().join("payload.json.j2");
        std::fs::write(&template, "{}").unwrap();
        let request = crate::ComposeRequest::file(
            template.clone(),
            crate::ConfiningRoot::new(root.path()).unwrap(),
            crate::ComposePolicy::default(),
        );
        let result = crate::ComposeResult {
            rendered_text: "{".to_owned(),
            resolve_result: crate::ResolveResult {
                resolved_path: template,
                ..Default::default()
            },
            ..Default::default()
        };
        let error = super::check_composed_output(&request, &result, true).unwrap_err();
        let detail = error.detail::<super::OutputCheckError>().unwrap();
        let source = error
            .source()
            .unwrap()
            .downcast_ref::<super::OutputCheckError>()
            .unwrap();
        assert_eq!(detail.diagnostics, source.diagnostics);
        assert_eq!(crate::diagnostics(&error), detail.diagnostics);
    }

    #[test]
    fn parser_accepts_json_document_shapes_and_whitespace() {
        for body in [" {\"name\":\"Ada\"} ", "[1, true, null]", "42", "\"text\""] {
            let checked =
                check_rendered_output(OutputFormat::Json, Path::new("payload.json.j2"), body)
                    .expect("valid JSON");
            assert_eq!(checked.body(), body);
        }
    }

    #[test]
    fn json_number_validation_preserves_grammar_beyond_f64_range() {
        let body = r#"{"n":1e400,"tiny":-1.2300e-4000}"#;
        assert_eq!(
            check_rendered_output(OutputFormat::Json, Path::new("numbers.json.j2"), body)
                .expect("valid number lexemes")
                .body(),
            body
        );
        let deep = format!("{}1e400{}", "[".repeat(128), "]".repeat(128));
        let error = check_rendered_output(OutputFormat::Json, Path::new("deep.json.j2"), &deep)
            .expect_err("depth remains bounded");
        assert_eq!(
            error.reason,
            super::OutputCheckReason::JsonDepthLimit {
                limit: 127,
                line: 1,
                column: 128,
                byte_offset: 127
            }
        );
        assert_eq!(
            error.diagnostics[0].code,
            crate::codes::ERR_RENDER_JSON_DEPTH_LIMIT
        );
    }

    #[test]
    fn depth_limit_conversion_preserves_the_exact_diagnostic_message() {
        let body = format!("\n{}0{}", "[".repeat(128), "]".repeat(128));
        let rejection = check_rendered_output(OutputFormat::Json, Path::new("deep.json.j2"), &body)
            .expect_err("depth remains bounded");
        let diagnostic = rejection.diagnostics[0].clone();
        let error = rejection.into_error();
        assert_eq!(error.message(), diagnostic.message);
        assert!(!error.message().contains(['{', '}']));
        assert!(!error.message().contains("<missing:"));
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(document["message"], diagnostic.message);
        assert_eq!(document["details"]["location"]["line"], 2);
        assert_eq!(document["details"]["location"]["column"], 128);
        assert_eq!(document["details"]["output_check"]["line"], 2);
        assert_eq!(document["details"]["output_check"]["column"], 128);
        assert_eq!(document["details"]["output_check"]["byte_offset"], 128);
    }

    #[test]
    fn json_depth_boundary_has_a_distinct_typed_failure() {
        for (open, close) in [("{\"a\":", "}"), ("[", "]")] {
            for depth in [127, 128, 10_000] {
                let body = format!("{}1{}", open.repeat(depth), close.repeat(depth));
                let result =
                    check_rendered_output(OutputFormat::Json, Path::new("deep.json.j2"), &body);
                if depth == 127 {
                    assert_eq!(result.expect("supported boundary").body(), body);
                } else {
                    let error = result.expect_err("bounded JSON depth");
                    assert_eq!(
                        error.reason,
                        super::OutputCheckReason::JsonDepthLimit {
                            limit: 127,
                            line: 1,
                            column: 127 * open.len() + 1,
                            byte_offset: 127 * open.len()
                        }
                    );
                    assert_eq!(
                        error.diagnostics[0].code,
                        crate::codes::ERR_RENDER_JSON_DEPTH_LIMIT
                    );
                }
            }
        }
    }

    #[test]
    fn malformed_json_before_the_depth_boundary_keeps_its_original_reason() {
        for prefix in ["x", "{\"a\" ", "1 "] {
            let body = format!("{prefix}{}1{}", "[".repeat(128), "]".repeat(128));
            let error =
                check_rendered_output(OutputFormat::Json, Path::new("malformed.json.j2"), &body)
                    .expect_err("syntax error before deep containers");
            assert!(matches!(
                error.reason,
                super::OutputCheckReason::InvalidJson { .. }
            ));
            assert_eq!(
                error.diagnostics[0].code,
                crate::codes::ERR_RENDER_JSON_MALFORMED
            );
        }
    }

    #[test]
    fn json_depth_scan_ignores_escaped_quotes_and_brackets_in_strings() {
        let text = format!("{}\"\\{}", "{[".repeat(200), "]}".repeat(200));
        let body =
            serde_json::to_string(&serde_json::json!({ "text": text })).expect("JSON string");
        assert_eq!(
            check_rendered_output(OutputFormat::Json, Path::new("string.json.j2"), &body)
                .expect("brackets in string")
                .body(),
            body
        );
    }

    #[test]
    fn output_format_detects_stacked_and_case_variant_json_suffixes() {
        for path in ["payload.json.j2.j2", "payload.JSON.j2"] {
            assert_eq!(
                OutputFormat::from_template_path(Path::new(path)),
                OutputFormat::Json,
                "path={path}"
            );
        }
    }

    #[test]
    fn parser_reports_location_without_echoing_secret_payload() {
        let error = check_rendered_output(
            OutputFormat::Json,
            Path::new("payload.json.j2"),
            "{\"secret\": \"TOP-SECRET\"",
        )
        .expect_err("malformed JSON");
        assert!(!error.diagnostics[0].message.contains("TOP-SECRET"));
        assert!(matches!(
            error.reason,
            super::OutputCheckReason::InvalidJson { line: 1, .. }
        ));
    }

    #[test]
    fn parser_error_can_identify_the_failing_multi_pass() {
        let error = check_rendered_output(
            OutputFormat::Json,
            Path::new("payload.json.j2"),
            "{\"value\": \"broken",
        )
        .expect_err("malformed JSON");
        assert_eq!(
            error.diagnostics[0].code,
            crate::codes::ERR_RENDER_JSON_MALFORMED
        );
    }

    #[test]
    fn non_json_check_preserves_body() {
        let checked = check_rendered_output(OutputFormat::Text, Path::new("notes.md.j2"), "body")
            .expect("text output is unchanged");
        assert_eq!(checked.body(), "body");
    }

    #[test]
    fn caller_supplied_format_is_authoritative_over_template_path() {
        let text = check_rendered_output(
            OutputFormat::Text,
            Path::new("payload.json.j2"),
            "not JSON, but valid text",
        )
        .expect("explicit text contract must not be replaced by the path extension");
        assert_eq!(text.meta().output_format(), OutputFormat::Text);

        let json = check_rendered_output(
            OutputFormat::Json,
            Path::new("payload.md.j2"),
            "{\"value\":true}",
        )
        .expect("explicit JSON contract must be checked even for a non-JSON path");
        assert_eq!(json.meta().output_format(), OutputFormat::Json);
    }

    #[test]
    fn checked_output_keeps_metadata_immutable_after_validation() {
        let meta =
            RenderCheckMeta::for_template_with_format("catalog-entry.md.j2", OutputFormat::Json)
                .with_json_escape_mode(Some(crate::renderer::JsonEscapeMode::Auto));
        let checked =
            check_rendered_output_with_meta(meta.clone(), "{\"value\":1}").expect("valid JSON");

        assert_eq!(checked.meta(), &meta);
        assert_eq!(checked.meta().template(), Path::new("catalog-entry.md.j2"));
        assert_eq!(
            checked.meta().json_escape_mode(),
            Some(crate::renderer::JsonEscapeMode::Auto)
        );
    }

    #[test]
    fn malformed_json_has_no_checked_output_to_emit() {
        let result = check_rendered_output(OutputFormat::Json, Path::new("payload.md.j2"), "{");
        assert!(result.is_err());
        assert!(matches!(
            result,
            Err(super::OutputCheckError {
                reason: super::OutputCheckReason::InvalidJson { .. },
                ..
            })
        ));
    }

    #[test]
    fn text_bytes_are_preserved_exactly() {
        let body = "line 1\r\nUnicode: café 🚀\r\n";
        let checked = check_rendered_output(OutputFormat::Text, Path::new("notes.json.j2"), body)
            .expect("text output is unchanged");
        let mut emitted = Vec::new();
        checked.emit(&mut emitted).unwrap();
        assert_eq!(emitted, body.as_bytes());
    }

    #[test]
    fn invalid_json_byte_offset_lands_on_a_char_boundary_with_multibyte_prefix() {
        let rendered = "\"\u{00e9}";
        let error =
            check_rendered_output(OutputFormat::Json, Path::new("payload.json.j2"), rendered)
                .expect_err("unterminated string is malformed JSON");
        let super::OutputCheckReason::InvalidJson { byte_offset, .. } = error.reason else {
            panic!("expected InvalidJson reason, got {:?}", error.reason);
        };
        assert!(byte_offset <= rendered.len());
        assert!(rendered.is_char_boundary(byte_offset));
        assert_eq!(byte_offset, rendered.len());
    }

    #[test]
    fn fuzz_002_byte_offset_tracks_mid_line_utf8_syntax_errors() {
        for rendered in [
            "[1, \"ascii\", X]",
            "[1, \"\u{00e9}\", X]",
            "[1, \"\u{4e2d}\", X]",
            "[1, \"\u{1f600}\", X]",
        ] {
            let error =
                check_rendered_output(OutputFormat::Json, Path::new("payload.json.j2"), rendered)
                    .expect_err("invalid token is malformed JSON");
            let super::OutputCheckReason::InvalidJson { byte_offset, .. } = error.reason else {
                panic!("expected InvalidJson reason, got {:?}", error.reason);
            };
            assert_eq!(byte_offset, rendered.find('X').expect("invalid token"));
            assert!(rendered.is_char_boundary(byte_offset));
        }
    }

    #[test]
    fn fuzz_002_byte_offset_tracks_multiline_and_crlf_syntax_errors() {
        for rendered in [
            "{\n  \"\u{00e9}\": 1,\n  X\n}",
            "{\r\n  \"\u{1f600}\": 1,\r\n  X\r\n}",
        ] {
            let error =
                check_rendered_output(OutputFormat::Json, Path::new("payload.json.j2"), rendered)
                    .expect_err("invalid token is malformed JSON");
            let super::OutputCheckReason::InvalidJson { byte_offset, .. } = error.reason else {
                panic!("expected InvalidJson reason, got {:?}", error.reason);
            };
            assert_eq!(byte_offset, rendered.find('X').expect("invalid token"));
            assert!(rendered.is_char_boundary(byte_offset));
        }
    }

    #[test]
    fn fuzz_002_byte_offset_uses_eof_after_multibyte_prefix() {
        for rendered in ["\"\u{00e9}", "\"\u{4e2d}", "\"\u{1f600}"] {
            let error =
                check_rendered_output(OutputFormat::Json, Path::new("payload.json.j2"), rendered)
                    .expect_err("unterminated string is malformed JSON");
            let super::OutputCheckReason::InvalidJson { byte_offset, .. } = error.reason else {
                panic!("expected InvalidJson reason, got {:?}", error.reason);
            };
            assert_eq!(byte_offset, rendered.len());
            assert!(rendered.is_char_boundary(byte_offset));
        }
    }

    #[test]
    fn report_states_are_explicit_and_only_checked_permits_emission() {
        let meta = RenderCheckMeta::for_template("payload.json.j2");
        let static_only = RenderCheckReport::StaticOnly {
            meta: meta.clone(),
            diagnostics: Vec::new(),
        };
        let checked = RenderCheckReport::RenderChecked {
            meta,
            checked_context: "2 variables".to_owned(),
            diagnostics: Vec::new(),
        };
        assert!(!static_only.permits_emission());
        assert!(checked.permits_emission());
        assert_eq!(
            serde_json::to_value(checked).unwrap()["state"],
            "render_checked"
        );
    }
}
