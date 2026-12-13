use std::fmt::Write as _;
use std::path::Path;

use anyhow::anyhow;
use sc_composer::{
    Diagnostic, DiagnosticCode, DiagnosticSeverity, ExtractError, ExtractionDiagnostic,
    ExtractionPathSegment, ExtractionReport, ExtractionSource, RawExtractionSource, RawPathSegment,
    RecoveryHint, RecoveryHintKind, XmlExtractionSource, XmlPathSegment,
};

use crate::cli::ExtractArgs;
use crate::path_utils::to_forward_slash;
use crate::{CommandError, print_json};

pub(crate) fn run_extract(json: bool, args: &ExtractArgs) -> Result<i32, CommandError> {
    let template = read_input(&args.template, "template")?;
    let rendered = read_input(&args.rendered, "rendered output")?;
    let include = parse_filter(&args.include, "include")?;
    let exclude = parse_filter(&args.exclude, "exclude")?;
    let request = sc_composer::ExtractRequest::new(
        &template,
        &rendered,
        args.format.into(),
        &include,
        &exclude,
    );
    let report = sc_composer::extract(&request).map_err(|error| extract_error(&error))?;

    if json {
        emit_json(args, &report).map_err(json_output_error)?;
    } else {
        emit_text(args, &report);
    }

    Ok(crate::exit_codes::SUCCESS)
}

fn read_input(path: &Path, label: &str) -> Result<String, CommandError> {
    std::fs::read_to_string(path).map_err(|error| {
        CommandError::usage_with_code_and_hints(
            anyhow!(error).context(format!("failed to read {label} file {}", path.display())),
            DiagnosticCode::ErrConfigRead,
            vec![RecoveryHint::new(RecoveryHintKind::InspectPath {
                path: path.to_owned(),
            })],
        )
    })
}

fn parse_filter(
    names: &[String],
    filter_name: &str,
) -> Result<Vec<sc_composer::VariableName>, CommandError> {
    names
        .iter()
        .map(|name| {
            sc_composer::VariableName::new(name).map_err(|error| {
                CommandError::usage_with_code_and_hints(
                    anyhow!("invalid {filter_name} variable `{name}`: {error}"),
                    DiagnosticCode::ErrExtractInvalidRequest,
                    vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                        key: format!("use a valid {filter_name} variable name"),
                    })],
                )
            })
        })
        .collect()
}

fn extract_error(error: &ExtractError) -> CommandError {
    let code = error.code();
    let message = extract_error_message(error);
    CommandError {
        exit_code: match error {
            ExtractError::InvalidRequest { .. } => crate::exit_codes::USAGE_FAIL,
            ExtractError::MalformedXml { .. }
            | ExtractError::UnsupportedSyntax { .. }
            | ExtractError::AmbiguousStructure { .. }
            | ExtractError::FormatError { .. } => crate::exit_codes::VALIDATION_OR_RENDER_FAIL,
        },
        diagnostic_code: Some(code),
        diagnostics: vec![Diagnostic::new(DiagnosticSeverity::Error, code, &message)],
        recovery_hints: error.recovery_hints().to_vec(),
        error: anyhow!(message),
    }
}

fn json_output_error(error: anyhow::Error) -> CommandError {
    CommandError::usage_with_code_and_hints(
        error.context("failed to write JSON output"),
        DiagnosticCode::ErrRenderWrite,
        vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: "JSON output destination (stdout)".to_owned(),
        })],
    )
}

fn extract_error_message(error: &ExtractError) -> String {
    match error {
        ExtractError::InvalidRequest { message, .. } => message.clone(),
        ExtractError::MalformedXml { diagnostic, .. }
        | ExtractError::UnsupportedSyntax { diagnostic, .. }
        | ExtractError::AmbiguousStructure { diagnostic, .. }
        | ExtractError::FormatError { diagnostic, .. } => diagnostic.message.clone(),
    }
}

fn emit_json(
    args: &ExtractArgs,
    report: &ExtractionReport<ExtractionPathSegment, ExtractionSource>,
) -> anyhow::Result<()> {
    print_json(
        serde_json::json!({
            "template": to_forward_slash(&args.template),
            "rendered": to_forward_slash(&args.rendered),
            "format": args.format.as_str(),
            "values": report
                .values
                .iter()
                .map(|(name, value)| (name.to_string(), value.clone()))
                .collect::<std::collections::BTreeMap<_, _>>(),
            "occurrences": report.occurrences.iter().map(OccurrenceView::from).collect::<Vec<_>>(),
            "confidence": report.confidence,
            "warnings": report.diagnostics,
        }),
        report
            .diagnostics
            .iter()
            .map(extraction_diagnostic)
            .collect(),
    )
}

fn emit_text(
    args: &ExtractArgs,
    report: &ExtractionReport<ExtractionPathSegment, ExtractionSource>,
) {
    println!("template: {}", to_forward_slash(&args.template));
    println!("rendered: {}", to_forward_slash(&args.rendered));
    println!("format: {}", args.format.as_str());
    println!("confidence: {:.4}", report.confidence);
    if report.values.is_empty() {
        println!("values: <none>");
    } else {
        println!("values:");
        for (name, value) in &report.values {
            println!("  {name}: {}", bounded_text(value));
        }
    }
    if report.occurrences.is_empty() {
        println!("occurrences: <none>");
    } else {
        println!("occurrences:");
        for occurrence in &report.occurrences {
            println!(
                "  {} at {} ({}) = {}",
                occurrence.variable,
                format_path(&occurrence.path),
                format_source(&occurrence.source),
                occurrence
                    .rendered_text
                    .as_deref()
                    .map_or_else(|| "<none>".to_owned(), bounded_text),
            );
        }
    }
    if report.diagnostics.is_empty() {
        println!("warnings: <none>");
    } else {
        println!("warnings:");
        for diagnostic in &report.diagnostics {
            println!("  {}: {}", diagnostic.code.as_str(), diagnostic.message);
        }
    }
}

fn bounded_text(value: &str) -> String {
    const MAX_CHARS: usize = 120;
    let mut chars = value.chars();
    let prefix = chars.by_ref().take(MAX_CHARS).collect::<String>();
    if chars.next().is_some() {
        format!("{prefix:?}...")
    } else {
        format!("{prefix:?}")
    }
}

fn format_path(path: &[ExtractionPathSegment]) -> String {
    let mut formatted = String::new();
    for segment in path {
        match segment {
            ExtractionPathSegment::Xml(XmlPathSegment::Element { name, ordinal }) => {
                let _ = write!(formatted, "/{name}[{ordinal}]");
            }
            ExtractionPathSegment::Xml(XmlPathSegment::Attribute { name }) => {
                let _ = write!(formatted, "@{name}");
            }
            ExtractionPathSegment::Json(sc_composer::JsonPathSegment::ObjectKey { key })
            | ExtractionPathSegment::Yaml(sc_composer::YamlPathSegment::MappingKey { key })
            | ExtractionPathSegment::Toml(sc_composer::TomlPathSegment::TableKey { key }) => {
                let _ = write!(formatted, ".{key}");
            }
            ExtractionPathSegment::Json(sc_composer::JsonPathSegment::ArrayIndex { index })
            | ExtractionPathSegment::Yaml(sc_composer::YamlPathSegment::SequenceIndex { index })
            | ExtractionPathSegment::Toml(sc_composer::TomlPathSegment::ArrayIndex { index }) => {
                let _ = write!(formatted, "[{index}]");
            }
            ExtractionPathSegment::Raw(RawPathSegment {
                byte_start,
                byte_end,
                line,
                column,
            }) => {
                let _ = write!(formatted, "text[{byte_start}..{byte_end}]@{line}:{column}");
            }
        }
    }
    formatted
}

fn format_source(source: &ExtractionSource) -> &'static str {
    match source {
        ExtractionSource::Xml(XmlExtractionSource::Attribute { .. }) => "attribute",
        ExtractionSource::Xml(XmlExtractionSource::TextNode) => "text_node",
        ExtractionSource::Xml(XmlExtractionSource::ElementContent) => "element_content",
        ExtractionSource::Json(sc_composer::JsonExtractionSource::StringValue)
        | ExtractionSource::Toml(sc_composer::TomlExtractionSource::StringValue) => "string_value",
        ExtractionSource::Yaml(sc_composer::YamlExtractionSource::StringScalar) => "string_scalar",
        ExtractionSource::Raw(RawExtractionSource::TextSpan) => "text_span",
    }
}

#[derive(serde::Serialize)]
struct OccurrenceView<'a> {
    variable: &'a sc_composer::VariableName,
    path: Vec<PathSegmentView<'a>>,
    source: SourceView<'a>,
    rendered_text: &'a Option<String>,
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PathSegmentView<'a> {
    Element {
        name: &'a str,
        ordinal: usize,
    },
    Attribute {
        name: &'a str,
    },
    ObjectKey {
        key: &'a str,
    },
    ArrayIndex {
        index: usize,
    },
    MappingKey {
        key: &'a str,
    },
    SequenceIndex {
        index: usize,
    },
    TableKey {
        key: &'a str,
    },
    TextSpan {
        byte_start: usize,
        byte_end: usize,
        line: usize,
        column: usize,
    },
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SourceView<'a> {
    Attribute { name: &'a str },
    TextNode,
    ElementContent,
    StringValue,
    StringScalar,
    TextSpan,
}

impl<'a> From<&'a sc_composer::ExtractionOccurrence<ExtractionPathSegment, ExtractionSource>>
    for OccurrenceView<'a>
{
    fn from(
        occurrence: &'a sc_composer::ExtractionOccurrence<ExtractionPathSegment, ExtractionSource>,
    ) -> Self {
        Self {
            variable: &occurrence.variable,
            path: occurrence.path.iter().map(PathSegmentView::from).collect(),
            source: SourceView::from(&occurrence.source),
            rendered_text: &occurrence.rendered_text,
        }
    }
}

impl<'a> From<&'a ExtractionPathSegment> for PathSegmentView<'a> {
    fn from(segment: &'a ExtractionPathSegment) -> Self {
        match segment {
            ExtractionPathSegment::Xml(XmlPathSegment::Element { name, ordinal }) => {
                Self::Element {
                    name,
                    ordinal: *ordinal,
                }
            }
            ExtractionPathSegment::Xml(XmlPathSegment::Attribute { name }) => {
                Self::Attribute { name }
            }
            ExtractionPathSegment::Json(sc_composer::JsonPathSegment::ObjectKey { key }) => {
                Self::ObjectKey { key }
            }
            ExtractionPathSegment::Json(sc_composer::JsonPathSegment::ArrayIndex { index })
            | ExtractionPathSegment::Toml(sc_composer::TomlPathSegment::ArrayIndex { index }) => {
                Self::ArrayIndex { index: *index }
            }
            ExtractionPathSegment::Yaml(sc_composer::YamlPathSegment::MappingKey { key }) => {
                Self::MappingKey { key }
            }
            ExtractionPathSegment::Yaml(sc_composer::YamlPathSegment::SequenceIndex { index }) => {
                Self::SequenceIndex { index: *index }
            }
            ExtractionPathSegment::Toml(sc_composer::TomlPathSegment::TableKey { key }) => {
                Self::TableKey { key }
            }
            ExtractionPathSegment::Raw(RawPathSegment {
                byte_start,
                byte_end,
                line,
                column,
            }) => Self::TextSpan {
                byte_start: *byte_start,
                byte_end: *byte_end,
                line: *line,
                column: *column,
            },
        }
    }
}

impl<'a> From<&'a ExtractionSource> for SourceView<'a> {
    fn from(source: &'a ExtractionSource) -> Self {
        match source {
            ExtractionSource::Xml(XmlExtractionSource::Attribute { name }) => {
                Self::Attribute { name }
            }
            ExtractionSource::Xml(XmlExtractionSource::TextNode) => Self::TextNode,
            ExtractionSource::Xml(XmlExtractionSource::ElementContent) => Self::ElementContent,
            ExtractionSource::Json(sc_composer::JsonExtractionSource::StringValue)
            | ExtractionSource::Toml(sc_composer::TomlExtractionSource::StringValue) => {
                Self::StringValue
            }
            ExtractionSource::Yaml(sc_composer::YamlExtractionSource::StringScalar) => {
                Self::StringScalar
            }
            ExtractionSource::Raw(RawExtractionSource::TextSpan) => Self::TextSpan,
        }
    }
}

fn extraction_diagnostic(diagnostic: &ExtractionDiagnostic) -> Diagnostic {
    Diagnostic::new(
        DiagnosticSeverity::Warning,
        diagnostic.code,
        diagnostic.message.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::json_output_error;
    use crate::exit_codes::USAGE_FAIL;
    use anyhow::anyhow;
    use sc_composer::DiagnosticCode;

    #[test]
    fn diagnostic_codes_keep_the_cli_wire_spelling() {
        for code in sc_composer::DiagnosticCode::ALL {
            assert_eq!(serde_json::to_value(code).unwrap(), code.as_str());
        }
    }

    #[test]
    fn json_output_error_preserves_diagnostic_and_recovery_metadata() {
        let error = json_output_error(anyhow!("stdout is closed"));

        assert_eq!(error.exit_code, USAGE_FAIL);
        assert_eq!(error.diagnostic_code, Some(DiagnosticCode::ErrRenderWrite));
        assert_eq!(error.diagnostics[0].code, DiagnosticCode::ErrRenderWrite);
        assert_eq!(error.recovery_hints.len(), 1);
    }
}
