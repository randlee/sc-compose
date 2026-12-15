use std::fmt::Write as _;
use std::path::Path;

use anyhow::anyhow;
use sc_composer::{
    Diagnostic, DiagnosticCode, DiagnosticSeverity, ExtractError, ExtractionDiagnostic,
    ExtractionPathSegment, ExtractionReport, ExtractionSource, RawPathSegment, RecoveryHint,
    RecoveryHintKind, XmlPathSegment,
};

use crate::cli::ExtractArgs;
use crate::{CommandError, print_json};
use sc_composer::to_forward_slash;

pub(crate) fn run_extract(
    args: &ExtractArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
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

    if context.json {
        emit_json(args, &report, context).map_err(json_output_error)?;
    } else {
        emit_text(args, &report)?;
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
    let message = error.message();
    let exit_code = if matches!(error, ExtractError::InvalidRequest { .. }) {
        crate::exit_codes::USAGE_FAIL
    } else {
        crate::exit_codes::VALIDATION_OR_RENDER_FAIL
    };
    let recovery_hints = error.recovery_hints().to_vec();
    let error = match std::error::Error::source(error).map(ToString::to_string) {
        Some(cause) => anyhow!(cause).context(message),
        None => anyhow!(message),
    };
    CommandError::with_code(exit_code, code, error, recovery_hints)
}

fn json_output_error(mut error: CommandError) -> CommandError {
    error.error = error.error.context("failed to write JSON output");
    error
        .recovery_hints
        .push(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: "JSON output destination (stdout)".to_owned(),
        }));
    error
}

fn emit_json(
    args: &ExtractArgs,
    report: &ExtractionReport<ExtractionPathSegment, ExtractionSource>,
    context: &crate::config_context::CommandContext,
) -> Result<(), CommandError> {
    let warnings = report
        .diagnostics
        .iter()
        .map(extraction_diagnostic_json)
        .collect::<Vec<_>>();
    print_json(
        Some(context),
        serde_json::json!({
            "template": to_forward_slash(&args.template),
            "rendered": to_forward_slash(&args.rendered),
            "format": sc_composer::ExtractFormat::from(args.format),
            "values": report
                .values
                .iter()
                .map(|(name, value)| (name.to_string(), value.clone()))
                .collect::<std::collections::BTreeMap<_, _>>(),
            "occurrences": report.occurrences.iter().map(extraction_occurrence_json).collect::<Vec<_>>(),
            "confidence": report.confidence,
            "warnings": warnings,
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
) -> Result<(), CommandError> {
    crate::checked_println!("template: {}", to_forward_slash(&args.template));
    crate::checked_println!("rendered: {}", to_forward_slash(&args.rendered));
    let format = serde_json::to_value(sc_composer::ExtractFormat::from(args.format))
        .expect("extract format serializes");
    crate::checked_println!("format: {}", format.as_str().expect("format is a string"));
    crate::checked_println!("confidence: {:.4}", report.confidence);
    if report.values.is_empty() {
        crate::checked_println!("values: <none>");
    } else {
        crate::checked_println!("values:");
        for (name, value) in &report.values {
            crate::checked_println!("  {name}: {}", bounded_text(value));
        }
    }
    if report.occurrences.is_empty() {
        crate::checked_println!("occurrences: <none>");
    } else {
        crate::checked_println!("occurrences:");
        for occurrence in &report.occurrences {
            crate::checked_println!(
                "  {} at {} ({}) = {}",
                occurrence.variable,
                format_path(&occurrence.path),
                occurrence.source.kind(),
                occurrence
                    .rendered_text
                    .as_deref()
                    .map_or_else(|| "<none>".to_owned(), bounded_text),
            );
        }
    }
    if report.diagnostics.is_empty() {
        crate::checked_println!("warnings: <none>");
    } else {
        crate::checked_println!("warnings:");
        for diagnostic in &report.diagnostics {
            crate::checked_println!("  {}: {}", diagnostic.code.as_str(), diagnostic.message);
        }
    }
    Ok(())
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

fn extraction_occurrence_json(
    occurrence: &sc_composer::ExtractionOccurrence<ExtractionPathSegment, ExtractionSource>,
) -> serde_json::Value {
    serde_json::json!({
        "variable": occurrence.variable.to_string(),
        "path": occurrence.path.iter().map(path_segment_json).collect::<Vec<_>>(),
        "source": source_json(&occurrence.source),
        "rendered_text": occurrence.rendered_text,
    })
}

fn path_segment_json(segment: &ExtractionPathSegment) -> serde_json::Value {
    let mut value = serde_json::json!({"kind": segment.kind()});
    if let Some(name) = segment.name() {
        let key = if matches!(segment.kind(), "element" | "attribute") {
            "name"
        } else {
            "key"
        };
        value[key] = serde_json::json!(name);
    }
    if let Some(index) = segment.ordinal() {
        let key = if segment.kind() == "element" {
            "ordinal"
        } else {
            "index"
        };
        value[key] = serde_json::json!(index);
    }
    if let ExtractionPathSegment::Raw(span) = segment {
        value["byte_start"] = serde_json::json!(span.byte_start);
        value["byte_end"] = serde_json::json!(span.byte_end);
        value["line"] = serde_json::json!(span.line);
        value["column"] = serde_json::json!(span.column);
    }
    value
}

fn source_json(source: &ExtractionSource) -> serde_json::Value {
    let mut value = serde_json::json!({"kind": source.kind()});
    if let Some(name) = source.name() {
        value["name"] = serde_json::json!(name);
    }
    value
}

fn extraction_diagnostic_json(diagnostic: &ExtractionDiagnostic) -> serde_json::Value {
    serde_json::json!({
        "code": diagnostic.code.as_str(),
        "kind": diagnostic.kind,
        "message": diagnostic.message,
        "occurrence": diagnostic.occurrence.map(|index| index.0),
    })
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
    use crate::exit_codes::VALIDATION_OR_RENDER_FAIL;
    use anyhow::anyhow;
    use sc_composer::DiagnosticCode;

    #[test]
    fn json_output_error_preserves_diagnostic_and_recovery_metadata() {
        let error = json_output_error(crate::CommandError::render_write(anyhow!(
            "stdout is closed"
        )));

        assert_eq!(error.exit_code, VALIDATION_OR_RENDER_FAIL);
        assert_eq!(error.diagnostic_code, Some(DiagnosticCode::ErrRenderWrite));
        assert_eq!(error.diagnostics[0].code, DiagnosticCode::ErrRenderWrite);
        assert_eq!(error.recovery_hints.len(), 1);
    }

    #[test]
    fn extract_conversion_retains_library_cause_once() {
        use std::error::Error as _;
        let error = sc_composer::extract(&sc_composer::ExtractRequest::new(
            r#"{"value": {{ value }}}"#,
            r#"{"value": 7}"#,
            sc_composer::ExtractFormat::Json,
            &[],
            &[],
        ))
        .unwrap_err();
        let code = error.code();
        let cause = error.source().unwrap().to_string();
        let converted = super::extract_error(&error);
        assert_eq!(converted.diagnostic_code, Some(code));
        let chain = converted
            .error
            .chain()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        assert_eq!(chain.iter().filter(|item| *item == &cause).count(), 1);
        assert_eq!(chain.len(), 2);
    }
}
