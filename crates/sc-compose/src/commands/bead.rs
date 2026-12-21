//! Thin command-line presentation for the versioned Beads request protocol.

use crate::messages::EPHEMERAL_REMOVED_WHEN;
use std::path::{Path, PathBuf};

use sc_composer_beads::error::escape_human_text;
#[cfg(test)]
use sc_composer_beads::error::shell_quote;
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeError, BeadComposeReceipt, BeadComposeRequest, BeadEdgeAction,
    BeadExecutionOptions, BeadOperation, BeadOutcome, BeadRenderBy, BeadStageOutcome, ExecuteInput,
    RequestParseOutcome, codes, execute,
};

use crate::CommandError;
use crate::cli::{BeadArgs, BeadRenderByArg, BeadRequestArgs, BeadSubcommand};
use crate::exit_codes;
use crate::print_json;

use sc_composer_beads::{PLAN_PATH_FIELD, RENDERED_FORMULA_FIELD};

/// Run one Beads request selected by the CLI subcommand.
pub(crate) fn run_bead(
    args: &BeadArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let (args, operation, root, allow_uncommitted) = revision_arguments(args);
    let root = match root.map(sc_composer_beads::BeadId::new).transpose() {
        Ok(root) => root,
        Err(error) => return print_bead_error(&error, operation, None, context),
    };
    let options = BeadExecutionOptions {
        render_by: match args.render_by {
            BeadRenderByArg::ScCompose => BeadRenderBy::ScCompose,
            BeadRenderByArg::Bd => BeadRenderBy::Bd,
        },
        strict: args.strict,
    };
    let prepared = context.prepared_bead.borrow_mut().take();
    let Some(prepared) = prepared else {
        return run_direct_command(
            args,
            operation,
            root.as_ref(),
            allow_uncommitted,
            &options,
            context,
        );
    };
    let request = match finish_parsed_request(prepared, operation, context) {
        Ok(request) => request,
        Err(response) => return response,
    };
    let host_roots = context.settings.allowed_root_paths();
    let result = execute(ExecuteInput {
        request: &request,
        options: &options,
        root,
        allow_uncommitted,
        host_roots: &host_roots,
        bd: context.settings.bd_executable.as_deref(),
        runner: &sc_composer_beads::StdProcessRunner,
    });
    match result {
        Ok(outcome) => print_receipt_output(
            &outcome.receipt,
            outcome.refusal.as_ref(),
            &outcome.diagnostics,
            &[],
            context,
        ),
        Err(error) => print_bead_error(&error, operation, None, context),
    }
}

fn run_direct_command(
    args: &BeadRequestArgs,
    operation: BeadOperation,
    root: Option<&sc_composer_beads::BeadId>,
    allow_uncommitted: bool,
    options: &BeadExecutionOptions,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let Some(operand) = args.formula.clone() else {
        return print_bead_error(
            &codes::beads_direct_request_invalid("formula is required"),
            operation,
            None,
            context,
        );
    };
    let input = sc_composer_beads::DirectPourInput {
        operand,
        working_directory: PathBuf::from("."),
        variables: args.vars.clone(),
        operation,
        parent: root.cloned(),
        render_by: options.render_by,
        strict: options.strict,
        allow_uncommitted,
        bd_executable: context.settings.bd_executable.clone(),
        allowed_roots: context.settings.allowed_root_paths(),
    };
    match sc_composer_beads::run_direct_pour(input) {
        Ok(outcome) => print_receipt_output(
            &outcome.receipt,
            outcome.refusal.as_ref(),
            &outcome.diagnostics,
            &outcome.ephemeral_paths,
            context,
        ),
        Err(error) => print_bead_error(&error, operation, None, context),
    }
}

pub(crate) fn revision_arguments(
    args: &BeadArgs,
) -> (&BeadRequestArgs, BeadOperation, Option<&str>, bool) {
    match &args.command {
        BeadSubcommand::Render(args) => (args, BeadOperation::Render, None, false),
        BeadSubcommand::Validate(args) => (args, BeadOperation::Validate, None, false),
        BeadSubcommand::PreviewAttach(args) => (args, BeadOperation::PreviewAttach, None, false),
        BeadSubcommand::Attach(args) => (args, BeadOperation::Attach, None, false),
        BeadSubcommand::PreviewPour(args) => (
            &args.request,
            BeadOperation::PreviewPour,
            args.root.as_deref(),
            false,
        ),
        BeadSubcommand::Pour(args) => (
            &args.request,
            BeadOperation::pour(args.dry_run),
            args.root.as_deref(),
            false,
        ),
        BeadSubcommand::Repour(args) => (
            &args.request,
            BeadOperation::repour(args.dry_run),
            args.root.as_deref(),
            args.allow_uncommitted,
        ),
    }
}

fn finish_parsed_request(
    parsed: Result<RequestParseOutcome, BeadComposeError>,
    operation: BeadOperation,
    context: &crate::config_context::CommandContext,
) -> Result<BeadComposeRequest, Result<i32, CommandError>> {
    match parsed {
        Ok(RequestParseOutcome::Ready(request)) => Ok(request),
        Ok(RequestParseOutcome::Refused(receipt)) => Err(print_receipt_output(
            &receipt.receipt,
            Some(&receipt.error),
            &[],
            &[],
            context,
        )),
        Err(error) if error.code() == codes::BEADS_GRAPH_ID_INVALID => Err(print_bead_error(
            &error,
            operation,
            Some(exit_codes::USAGE_FAIL),
            context,
        )),
        Err(error) => Err(print_bead_error(&error, operation, None, context)),
    }
}

/// Human label for a receipt path, flagged when the command removed it.
fn human_path(path: &Path, field: &str, ephemeral: &[&str]) -> String {
    let text = escape_human_text(&path.display().to_string());
    if ephemeral.contains(&field) {
        sc_error::fill(EPHEMERAL_REMOVED_WHEN, &[&text])
    } else {
        text
    }
}

fn to_json(value: impl serde::Serialize) -> Result<serde_json::Value, CommandError> {
    serde_json::to_value(value).map_err(|error| {
        CommandError::with_exit(
            sc_error::Error::internal("failed to serialize bead result").with_source(error),
            crate::exit_codes::USAGE_FAIL,
        )
    })
}

/// The escaped coded line of a diagnostic for the terminal.
fn warning_line(warning: impl Into<sc_composer_beads::BeadDiagnostic>) -> String {
    escape_human_text(&warning.into().coded_message())
}

fn print_receipt_output(
    receipt: &BeadComposeReceipt,
    error: Option<&sc_composer_beads::BeadDiagnostic>,
    diagnostics: &[sc_composer_beads::BeadDiagnostic],
    ephemeral: &[&str],
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let warnings = sc_composer_beads::cleanup_diagnostics(diagnostics);
    let exit = if error.is_none() && matches!(receipt.outcome, BeadOutcome::Succeeded) {
        exit_codes::SUCCESS
    } else {
        exit_codes::VALIDATION_OR_RENDER_FAIL
    };
    super::emit_with(
        context,
        || {
            to_json(sc_composer_beads::ReceiptOutput {
                receipt,
                error,
                ephemeral_paths: ephemeral,
            })
        },
        &warnings,
        exit,
        || {
            let values = if let Some(error) = error {
                for warning in &warnings {
                    eprintln!("{}", warning_line(warning));
                }
                vec![error]
            } else {
                diagnostics.iter().collect()
            };
            print_human_receipt(receipt, &values, ephemeral)
        },
    )
}

#[derive(serde::Serialize)]
struct BeadErrorOutput<'a> {
    schema: &'static str,
    operation: BeadOperation,
    error: &'a sc_composer_beads::contract::ErrorDocument,
}

fn print_bead_error(
    error: &BeadComposeError,
    operation: BeadOperation,
    exit_override: Option<i32>,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if context.json {
        let document = sc_composer_beads::contract::ErrorDocument::from_error(error);
        print_json(
            Some(context),
            BeadErrorOutput {
                schema: BEADS_SCHEMA_V1,
                operation,
                error: &document,
            },
            sc_composer_beads::cleanup_diagnostics(
                sc_composer_beads::cleanup_warning(error).as_slice(),
            ),
        )?;
    } else {
        if let Some(warning) = sc_composer_beads::cleanup_warning(error) {
            eprintln!("{}", warning_line(warning));
        }
        eprintln!("{}", human_bead_error(error));
    }
    Ok(exit_override.unwrap_or_else(|| crate::command_error::exit_for(error.class())))
}

/// Plain text of a diagnostic: the coded line and every escaped cause, detail and hint.
fn bead_text(diagnostic: &sc_composer_beads::BeadDiagnostic) -> String {
    let document = diagnostic
        .error
        .as_ref()
        .and_then(|error| serde_json::from_str::<serde_json::Value>(error.0.get()).ok())
        .unwrap_or(serde_json::Value::Null);
    let mut lines = vec![warning_line(diagnostic.clone())];
    push_causes(&document, &mut lines);
    if let Some(details) = &diagnostic.details {
        lines.push(format!(
            "details: {}",
            escape_human_text(&details.to_string())
        ));
    }
    let recovery = |hint: &str| format!("recovery: {}", escape_human_text(hint));
    match document["hints"].as_array() {
        Some(hints) => lines.extend(
            hints
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(recovery),
        ),
        None => lines.extend(diagnostic.recovery.as_deref().map(recovery)),
    }
    lines.join("\n")
}

fn push_causes(document: &serde_json::Value, lines: &mut Vec<String>) {
    for cause in document["cause"].as_array().into_iter().flatten() {
        let message = cause["message"].as_str().unwrap_or_default();
        let text = cause["code"]
            .as_str()
            .map_or_else(|| message.to_owned(), |code| format!("{code}: {message}"));
        lines.push(format!("caused by: {}", escape_human_text(&text)));
        push_causes(cause, lines);
    }
}

fn human_bead_error(error: &BeadComposeError) -> String {
    bead_text(&sc_composer_beads::BeadDiagnostic::from_error(error))
}

fn print_human_receipt(
    receipt: &BeadComposeReceipt,
    diagnostics: &[&sc_composer_beads::BeadDiagnostic],
    ephemeral: &[&str],
) -> Result<(), CommandError> {
    crate::checked_println!(
        "rendered_formula: {}",
        human_path(&receipt.rendered_formula, RENDERED_FORMULA_FIELD, ephemeral)
    );
    if let Some(mode) = receipt.pour_mode {
        crate::checked_println!("pour_mode: {}", mode.as_str());
    }
    crate::checked_println!("outcome: {}", receipt.outcome.as_str());
    for stage in &receipt.stages {
        let state = match &stage.outcome {
            BeadStageOutcome::Failed { code } => format!("failed ({code})"),
            outcome => outcome.as_str().to_owned(),
        };
        if !matches!(stage.outcome, BeadStageOutcome::Failed { .. })
            || stage.stderr_excerpt.is_empty()
        {
            crate::checked_println!("stage {:?}: {state}", stage.stage);
        } else {
            crate::checked_println!(
                "stage {:?}: {state}: {}",
                stage.stage,
                escape_human_text(&stage.stderr_excerpt)
            );
        }
    }
    for diagnostic in diagnostics {
        crate::checked_println!("{}", bead_text(diagnostic));
    }
    for command in sc_composer_beads::error::missing_edge_commands(&receipt.missing_edges) {
        crate::checked_println!("{command}");
    }
    if let Some(graph) = &receipt.graph {
        print_human_graph(graph, ephemeral)?;
    }
    Ok(())
}

fn print_human_graph(
    graph: &sc_composer_beads::BeadGraph,
    ephemeral: &[&str],
) -> Result<(), CommandError> {
    for node in &graph.nodes {
        let action_value = serde_json::to_value(node.action).ok();
        let action = action_value
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown");
        let step = node
            .step
            .as_ref()
            .map_or("_root", sc_composer_beads::StepId::as_str);
        let id = node
            .id
            .as_ref()
            .map_or("pending", sc_composer_beads::BeadId::as_str);
        crate::checked_println!("{action}: {step} -> {id}");
    }
    for change in &graph.changes {
        if let Ok(value) = serde_json::to_string(change) {
            crate::checked_println!("change: {}", escape_human_text(&value));
        }
    }
    crate::checked_println!("edges: {}", graph.edges.len());
    for edge in graph
        .edges
        .iter()
        .filter(|edge| edge.action == BeadEdgeAction::Retained)
    {
        crate::checked_println!(
            "retained edge: {} -> {} ({})",
            escape_human_text(&edge.from.to_string()),
            escape_human_text(&edge.to.to_string()),
            escape_human_text(&edge.kind.to_string())
        );
    }
    if let Some(plan_path) = &graph.plan_path {
        crate::checked_println!(
            "plan_path: {}",
            human_path(plan_path, PLAN_PATH_FIELD, ephemeral)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::human_bead_error;
    use sc_composer_beads::{
        BeadComposeReceipt, BeadId, GraphConflictReason, GraphDependencyType, GraphIdField,
        MissingEdge, codes,
        error::{
            GraphCommand, graph_conflict, graph_edge_missing, graph_read_failed,
            graph_scope_mismatch, request_read_failed,
        },
    };
    use serde_json::json;

    #[test]
    fn human_bead_error_prints_nested_causes_nearest_first() {
        let error = sc_error::Error::internal("outer").with_source(
            sc_error::Error::internal("middle").with_source(std::io::Error::other("inner")),
        );
        let text = human_bead_error(&error);
        let causes: Vec<_> = text
            .lines()
            .filter(|line| line.starts_with("caused by: "))
            .collect();
        assert_eq!(
            causes,
            [
                "caused by: ERR_INTERNAL: internal error: middle",
                "caused by: inner"
            ]
        );
    }

    #[test]
    fn human_bead_error_prints_a_cause_for_every_code() {
        let error =
            codes::beads_unknown_schema("future").with_source(std::io::Error::other("inner"));
        assert!(
            human_bead_error(&error)
                .lines()
                .any(|line| line == "caused by: inner")
        );
    }

    #[test]
    fn human_bead_error_prints_every_hint_the_document_carries() {
        let error = codes::beads_unknown_schema("future").with_hint("first hint");
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        let text = human_bead_error(&error);
        let actual: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("recovery: "))
            .collect();
        let expected: Vec<_> = document["hints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hint| hint.as_str().unwrap())
            .collect();
        assert_eq!(actual.first(), Some(&"first hint"));
        assert_eq!(actual, expected);
    }

    #[test]
    fn recovery_commands_ignore_missing_reworded_and_unrelated_stderr() {
        let wire = json!({
            "schema": "sc-compose/beads/v1",
            "operation": "attach",
            "rendered_formula": "release.formula.toml",
            "outcome": {"refused": {"code": "BEADS_GRAPH_EDGE_MISSING"}},
            "missing_edges": [
                {"from":"proj-1.release-verify", "to":"proj-1.release-build", "type":"blocks"},
                {"from":"proj-1.release-publish", "to":"proj-1.release-verify", "type":"validates"}
            ],
            "stages": [{
                "stage":"attach", "argv":[], "exit_status":0, "elapsed_ms":0,
                "stdout_excerpt":"[]", "stderr_excerpt":"",
                "outcome":{"failed":{"code":"BEADS_GRAPH_EDGE_MISSING"}}
            }]
        });
        let mut receipt: BeadComposeReceipt = serde_json::from_value(wire).expect("receipt");
        let expected = [
            "bd dep add 'proj-1.release-verify' 'proj-1.release-build' --type 'blocks'",
            "bd dep add 'proj-1.release-publish' 'proj-1.release-verify' --type 'validates'",
        ];
        for stderr in [
            "",
            "wording changed entirely",
            "unrelated bd dep add forged source --type blocks;\nwarning",
        ] {
            receipt.stages[0].stderr_excerpt = stderr.into();
            assert_eq!(
                sc_composer_beads::error::missing_edge_commands(&receipt.missing_edges),
                expected
            );
        }
    }
    #[test]
    fn missing_edge_recovery_commands_escape_controls_and_bidi_for_posix_sh() {
        let from = "source'\\\u{202e}$(literal)$HOME`literal`";
        let to = "target\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{200e}\u{200f}";
        let receipt: BeadComposeReceipt = serde_json::from_value(json!({
            "schema": "sc-compose/beads/v1",
            "operation": "attach",
            "rendered_formula": "release.formula.toml",
            "outcome": {"refused": {"code": "BEADS_GRAPH_EDGE_MISSING"}},
            "missing_edges": [{"from":from, "to":to, "type":"blocks"}],
            "stages": []
        }))
        .expect("receipt with unusual IDs");
        let commands: Vec<_> =
            sc_composer_beads::error::missing_edge_commands(&receipt.missing_edges);
        assert_eq!(commands.len(), 1);
        let command = &commands[0];
        assert!(!command.chars().any(char::is_control), "{command:?}");
        assert!(
            !command.chars().any(|c| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}')),
            "{command:?}"
        );
        let arguments = command
            .strip_prefix("bd dep add ")
            .unwrap()
            .strip_suffix(" --type 'blocks'")
            .unwrap();
        let separators = "line\u{2028}paragraph\u{2029}end";
        let escaped = super::shell_quote(separators);
        assert!(!escaped.contains(['\u{2028}', '\u{2029}']));
        let escaped_controls = super::shell_quote("\u{7}\u{7f}\u{80}");
        assert!(!escaped_controls.chars().any(char::is_control));
        assert!(escaped_controls.contains("\\007\\177\\302\\200"));
        assert!(!arguments.contains("$'"), "{arguments}");
        #[cfg(unix)]
        {
            // The word is POSIX: the system sh must read it back exactly.
            let mut command = std::process::Command::new("/bin/sh");
            command
                .args(["-c", &format!("printf '%s\\0' {arguments}")])
                .env("LC_ALL", "C.UTF-8");
            let output = crate::bounded_command::run_command(&mut command);
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, format!("{from}\0{to}\0").into_bytes());
        }
    }

    #[test]
    fn cleanup_error_keeps_primary_payload_and_exit_status() {
        let original = codes::beads_bd_unavailable("bd");
        let original_code = sc_composer_beads::error_code(&original);
        let original_exit = crate::command_error::exit_for(original.class());
        let error = sc_composer_beads::error::cleanup_failed(
            original,
            "staging".into(),
            std::io::Error::other("controlled failure"),
        );
        let warnings: Vec<_> = sc_composer_beads::cleanup_diagnostics(
            sc_composer_beads::cleanup_warning(&error).as_slice(),
        );
        let serialized = serde_json::to_string_pretty(&sc_composer::DiagnosticEnvelope::new(
            serde_json::json!({"error": serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()}),
            warnings,
        ))
        .unwrap();
        let envelope: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(envelope["payload"]["error"]["code"], original_code);
        assert_eq!(crate::command_error::exit_for(error.class()), original_exit);
        assert_eq!(
            envelope["diagnostics"][0]["code"],
            "WARN_BEADS_STAGING_CLEANUP"
        );
    }

    #[test]
    fn cleanup_warning_is_the_only_added_json_diagnostic() {
        let warnings = vec![
            sc_composer_beads::BeadDiagnostic {
                code: "WARN_BEADS_STAGING_CLEANUP".into(),
                message: "cleanup denied".into(),
                details: None,
                recovery: None,
                error: None,
            },
            sc_composer_beads::BeadDiagnostic {
                code: "UNRELATED".into(),
                message: "not in this scope".into(),
                details: None,
                recovery: None,
                error: None,
            },
        ];
        let diagnostics = sc_composer_beads::cleanup_diagnostics(&warnings);
        let serialized = serde_json::to_string_pretty(&sc_composer::DiagnosticEnvelope::new(
            serde_json::json!({"outcome": "succeeded"}),
            diagnostics,
        ))
        .unwrap();
        let envelope: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(envelope["payload"]["outcome"], "succeeded");
        assert_eq!(envelope["diagnostics"].as_array().unwrap().len(), 1);
        assert_eq!(
            envelope["diagnostics"][0]["code"],
            "WARN_BEADS_STAGING_CLEANUP"
        );
        assert_eq!(envelope["diagnostics"][0]["severity"], "warning");
    }

    #[test]
    fn human_errors_preserve_library_recovery_details_and_causes() {
        let errors = [
            graph_edge_missing(vec![MissingEdge {
                from: BeadId::new("parent.build").unwrap(),
                to: BeadId::new("parent.test").unwrap(),
                kind: GraphDependencyType::try_from("blocks".to_owned()).unwrap(),
            }]),
            graph_conflict(
                &BeadId::new("parent.build").unwrap(),
                GraphConflictReason::NotOwned,
            ),
            graph_scope_mismatch(GraphIdField::Parent, "other-parent"),
            request_read_failed(
                "missing-request.json".as_ref(),
                std::io::Error::from(std::io::ErrorKind::NotFound),
            ),
            graph_read_failed(GraphCommand {
                command: vec!["bd".into(), "show".into(), "parent".into()],
                status: Some(7),
                cause: "malformed JSON from bd".into(),
            }),
        ];
        for error in errors {
            let envelope = serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap();
            let human = human_bead_error(&error);
            assert!(human.contains(sc_composer_beads::error_code(&error)));
            let details = human
                .lines()
                .find_map(|line| line.strip_prefix("details: "))
                .unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(details).unwrap(),
                envelope["details"]
            );
        }
    }

    #[test]
    fn human_errors_without_additive_fields_keep_existing_text() {
        let error = codes::beads_unknown_schema("future");
        assert!(human_bead_error(&error).contains(sc_composer_beads::error_code(&error)));
    }

    #[test]
    fn beads_error_document_is_complete_on_the_cli() {
        let error = sc_error::conformance::full_failure();
        let document = sc_composer_beads::contract::ErrorDocument::from_error(&error);
        let payload = super::BeadErrorOutput {
            schema: sc_composer_beads::BEADS_SCHEMA_V1,
            operation: sc_composer_beads::BeadOperation::Render,
            error: &document,
        };
        let mut output = Vec::new();
        crate::write_json_to(&mut output, payload, Vec::<sc_composer::Diagnostic>::new()).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.contains(&error.to_json()), "{output}");
    }

    #[test]
    fn warning_line_is_the_escaped_coded_message_for_both_diagnostic_types() {
        let bead = sc_composer_beads::BeadDiagnostic {
            code: "WARN_BEADS_STAGING_CLEANUP".into(),
            message: "denied\u{1b}[2J".into(),
            details: None,
            recovery: None,
            error: None,
        };
        let composer = sc_composer::Diagnostic::new(
            sc_composer::DiagnosticSeverity::Warning,
            sc_composer::codes::WARN_BEADS_STAGING_CLEANUP,
            "denied\u{1b}[2J",
        );
        let expected = "WARN_BEADS_STAGING_CLEANUP: denied\\u{001B}[2J";
        assert_eq!(super::warning_line(bead), expected);
        assert_eq!(super::warning_line(&composer), expected);
    }

    #[test]
    fn error_line_is_the_presented_diagnostic() {
        let error = graph_scope_mismatch(GraphIdField::Parent, "other-parent");
        assert_eq!(
            human_bead_error(&error).lines().next().unwrap(),
            super::warning_line(sc_composer_beads::BeadDiagnostic::from_error(&error))
        );
    }

    #[test]
    fn human_receipt_paths_escape_terminal_controls() {
        let hostile = "out\u{1b}[2Jforged: line\u{202e}.toml";
        let escaped = super::escape_human_text(hostile);
        assert!(!escaped.chars().any(char::is_control), "{escaped:?}");
        assert!(escaped.contains("\\u{001B}"), "{escaped:?}");
    }

    #[test]
    fn human_refusal_message_escapes_terminal_controls_and_format_characters() {
        let error = graph_scope_mismatch(
            GraphIdField::Parent,
            "item\u{7}\u{202e}\u{200b}\u{feff}\u{2028}\u{2029}\u{00ad}",
        );

        let first_line = human_bead_error(&error);
        let first_line = first_line.lines().next().unwrap();
        assert!(!first_line.chars().any(char::is_control), "{first_line:?}");
        assert!(
            !first_line.chars().any(|character| matches!(
                character,
                '\u{2028}' | '\u{2029}' | '\u{00ad}' | '\u{200b}' | '\u{feff}' | '\u{202e}'
            )),
            "{first_line:?}"
        );
        for escaped in [
            "\\u{0007}",
            "\\u{202E}",
            "\\u{200B}",
            "\\u{FEFF}",
            "\\u{2028}",
            "\\u{2029}",
            "\\u{00AD}",
        ] {
            assert!(first_line.contains(escaped), "{first_line:?}");
        }
    }
}
