//! Thin command-line presentation for the versioned Beads request protocol.

use std::fs;
use std::path::{Path, PathBuf};

use sc_composer_beads::error::escape_human_text;
#[cfg(test)]
use sc_composer_beads::error::shell_quote;
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeError, BeadComposeReceipt, BeadComposeRequest, BeadEdgeAction,
    BeadErrorClass, BeadExecutionOptions, BeadOperation, BeadOutcome, BeadRenderBy,
    BeadStageOutcome, ExecuteInput, RefusedBeadComposeReceipt, RequestParseOutcome, execute,
    parse_request_for_operation,
};

use crate::CommandError;
use crate::cli::{BeadArgs, BeadRenderByArg, BeadRequestArgs, BeadSubcommand, ParsedBeadRoot};
use crate::exit_codes;
use crate::print_json;

const RENDERED_FORMULA_FIELD: &str = "rendered_formula";
const PLAN_PATH_FIELD: &str = "graph.plan_path";

/// Run one Beads request selected by the CLI subcommand.
pub(crate) fn run_bead(
    args: &BeadArgs,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let (args, operation, root, allow_uncommitted) = revision_arguments(args);
    let json = context.json;
    let root = match root.map(ParsedBeadRoot::get).transpose() {
        Ok(root) => root,
        Err(error) => return print_bead_error(&error, operation, json, context),
    };
    let options = BeadExecutionOptions {
        render_by: match args.render_by {
            BeadRenderByArg::ScCompose => BeadRenderBy::ScCompose,
            BeadRenderByArg::Bd => BeadRenderBy::Bd,
        },
        strict: args.strict,
    };
    let Some(request_path) = args.request.as_deref() else {
        return run_direct_command(args, operation, root, allow_uncommitted, &options, context);
    };
    let request = match request_from_args(request_path, operation, json, context) {
        Ok(prepared) => prepared,
        Err(response) => return response,
    };
    let host_roots = context
        .settings
        .allowed_roots
        .iter()
        .map(|root| root.path.clone())
        .collect::<Vec<_>>();
    let result = execute(ExecuteInput {
        request: &request,
        options: &options,
        root: root.cloned(),
        allow_uncommitted,
        host_roots: &host_roots,
        bd: context
            .settings
            .bd_executable
            .as_ref()
            .map(|path| path.value.as_path()),
        runner: &sc_composer_beads::StdProcessRunner,
    });
    let ephemeral = [];
    match result {
        Ok(outcome) => {
            if let Some(error) = outcome.refusal {
                return print_refused_receipt(
                    &RefusedBeadComposeReceipt {
                        receipt: outcome.receipt,
                        error,
                    },
                    json,
                    &ephemeral,
                    &[],
                    context,
                );
            }
            let diagnostics = outcome
                .diagnostics
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| CommandError::usage(error.into()))?;
            print_receipt(&outcome.receipt, json, &diagnostics, &ephemeral, context)
        }
        Err(error) => print_bead_error(&error, operation, json, context),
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
    let json = context.json;
    let Some(operand) = args.formula.clone() else {
        return print_bead_error(
            &BeadComposeError::DirectRequestInvalid {
                message: "formula is required".into(),
            },
            operation,
            json,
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
        bd_executable: context
            .settings
            .bd_executable
            .as_ref()
            .map(|value| value.value.clone()),
        allowed_roots: context
            .settings
            .allowed_roots
            .iter()
            .map(|value| value.path.clone())
            .collect(),
    };
    match sc_composer_beads::run_direct_pour(input) {
        Ok(outcome) => {
            let warnings = cleanup_diagnostics(&outcome.diagnostics);
            if let Some(error) = outcome.refusal {
                return print_refused_receipt(
                    &RefusedBeadComposeReceipt {
                        receipt: outcome.receipt,
                        error,
                    },
                    json,
                    &outcome.ephemeral_paths,
                    &warnings,
                    context,
                );
            }
            let diagnostics = outcome
                .diagnostics
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| CommandError::usage(error.into()))?;
            print_receipt(
                &outcome.receipt,
                json,
                &diagnostics,
                &outcome.ephemeral_paths,
                context,
            )
        }
        Err(error) => print_bead_error(&error, operation, json, context),
    }
}

pub(crate) fn revision_arguments(
    args: &BeadArgs,
) -> (
    &BeadRequestArgs,
    BeadOperation,
    Option<&ParsedBeadRoot>,
    bool,
) {
    match &args.command {
        BeadSubcommand::Render(args) => (args, BeadOperation::Render, None, false),
        BeadSubcommand::Validate(args) => (args, BeadOperation::Validate, None, false),
        BeadSubcommand::PreviewAttach(args) => (args, BeadOperation::PreviewAttach, None, false),
        BeadSubcommand::Attach(args) => (args, BeadOperation::Attach, None, false),
        BeadSubcommand::PreviewPour(args) => (
            &args.request,
            BeadOperation::PreviewPour,
            args.root.as_ref(),
            false,
        ),
        BeadSubcommand::Pour(args) => (
            &args.request,
            if args.dry_run {
                BeadOperation::PreviewPour
            } else {
                BeadOperation::Pour
            },
            args.root.as_ref(),
            false,
        ),
        BeadSubcommand::Repour(args) => (
            &args.request,
            if args.dry_run {
                BeadOperation::PreviewRepour
            } else {
                BeadOperation::Repour
            },
            args.root.as_ref(),
            args.allow_uncommitted,
        ),
    }
}

fn request_from_args(
    request_path: &Path,
    operation: BeadOperation,
    json: bool,
    context: &crate::config_context::CommandContext,
) -> Result<BeadComposeRequest, Result<i32, CommandError>> {
    if let Some(prepared) = context.prepared_bead.borrow_mut().take() {
        return finish_parsed_request(prepared, operation, json, context);
    }
    let input = match fs::read_to_string(request_path) {
        Ok(input) => input,
        Err(error) => {
            let error = BeadComposeError::RequestReadFailed {
                path: request_path.to_path_buf(),
                source: error,
            };
            return Err(print_bead_error(&error, operation, json, context));
        }
    };
    finish_parsed_request(
        parse_request_for_operation(&input, operation),
        operation,
        json,
        context,
    )
}

fn finish_parsed_request(
    parsed: Result<RequestParseOutcome, BeadComposeError>,
    operation: BeadOperation,
    json: bool,
    context: &crate::config_context::CommandContext,
) -> Result<BeadComposeRequest, Result<i32, CommandError>> {
    match parsed {
        Ok(RequestParseOutcome::Ready(request)) => Ok(request),
        Ok(RequestParseOutcome::Refused(receipt)) => {
            Err(print_refused_receipt(&receipt, json, &[], &[], context))
        }
        Err(error @ BeadComposeError::GraphIdInvalid { .. }) => Err(print_bead_error_with_exit(
            &error,
            operation,
            json,
            exit_codes::USAGE_FAIL,
            context,
        )),
        Err(error) => Err(print_bead_error(&error, operation, json, context)),
    }
}

fn print_refused_receipt(
    receipt: &RefusedBeadComposeReceipt,
    json: bool,
    ephemeral: &[&str],
    warnings: &[sc_composer::Diagnostic],
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if json {
        print_json(
            Some(context),
            with_ephemeral_paths(receipt, ephemeral)?,
            warnings.to_vec(),
        )?;
    } else {
        for warning in warnings {
            eprintln!(
                "{}: {}",
                warning.code.as_str(),
                escape_human_text(&warning.message)
            );
        }
        let diagnostic = serde_json::to_value(&receipt.error)
            .map_err(|error| CommandError::usage(error.into()))?;
        print_human_receipt(&receipt.receipt, &[diagnostic], ephemeral)?;
    }
    Ok(exit_codes::VALIDATION_OR_RENDER_FAIL)
}

/// The JSON receipt plus an additive `ephemeral_paths` list naming the
/// receipt fields whose files were removed when the command ended. The field
/// is absent when every reported path is kept.
fn with_ephemeral_paths(
    receipt: &impl serde::Serialize,
    ephemeral: &[&str],
) -> Result<serde_json::Value, CommandError> {
    let mut value =
        serde_json::to_value(receipt).map_err(|error| CommandError::usage(error.into()))?;
    if !ephemeral.is_empty()
        && let Some(fields) = value.as_object_mut()
    {
        fields.insert("ephemeral_paths".into(), serde_json::json!(ephemeral));
    }
    Ok(value)
}

/// Human label for a receipt path, flagged when the command removed it.
fn human_path(path: &Path, field: &str, ephemeral: &[&str]) -> String {
    let text = escape_human_text(&path.display().to_string());
    if ephemeral.contains(&field) {
        format!("{text} (ephemeral: removed when this command exited)")
    } else {
        text
    }
}

fn print_receipt(
    receipt: &BeadComposeReceipt,
    json: bool,
    diagnostics: &[serde_json::Value],
    ephemeral: &[&str],
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let exit_code = match &receipt.outcome {
        BeadOutcome::Succeeded => exit_codes::SUCCESS,
        _ => exit_codes::VALIDATION_OR_RENDER_FAIL,
    };
    if json {
        print_json(
            Some(context),
            with_ephemeral_paths(receipt, ephemeral)?,
            cleanup_diagnostics_json(diagnostics),
        )?;
    } else {
        print_human_receipt(receipt, diagnostics, ephemeral)?;
    }
    Ok(exit_code)
}

fn cleanup_diagnostic(warning: &sc_composer_beads::BeadDiagnostic) -> sc_composer::Diagnostic {
    sc_composer::Diagnostic::new(
        sc_composer::DiagnosticSeverity::Warning,
        sc_composer::DiagnosticCode::WarnBeadsStagingCleanup,
        warning.message.clone(),
    )
}

fn cleanup_diagnostics(
    warnings: &[sc_composer_beads::BeadDiagnostic],
) -> Vec<sc_composer::Diagnostic> {
    warnings
        .iter()
        .filter(|warning| warning.code == "WARN_BEADS_STAGING_CLEANUP")
        .map(cleanup_diagnostic)
        .collect()
}

fn cleanup_diagnostics_json(warnings: &[serde_json::Value]) -> Vec<sc_composer::Diagnostic> {
    warnings
        .iter()
        .filter(|warning| {
            warning.get("code").and_then(serde_json::Value::as_str)
                == Some("WARN_BEADS_STAGING_CLEANUP")
        })
        .filter_map(|warning| warning.get("message").and_then(serde_json::Value::as_str))
        .map(|message| {
            sc_composer::Diagnostic::new(
                sc_composer::DiagnosticSeverity::Warning,
                sc_composer::DiagnosticCode::WarnBeadsStagingCleanup,
                message,
            )
        })
        .collect()
}

fn print_bead_error(
    error: &BeadComposeError,
    operation: BeadOperation,
    json: bool,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let exit_code = bead_error_exit_code(error);
    print_bead_error_with_exit(error, operation, json, exit_code, context)
}

fn bead_error_exit_code(error: &BeadComposeError) -> i32 {
    match error.class() {
        BeadErrorClass::Request => exit_codes::USAGE_FAIL,
        // An execution failure, or a class added by a newer library.
        _ => exit_codes::VALIDATION_OR_RENDER_FAIL,
    }
}

fn print_bead_error_with_exit(
    error: &BeadComposeError,
    operation: BeadOperation,
    json: bool,
    exit_code: i32,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    if json {
        print_json(
            Some(context),
            serde_json::json!({
                "schema": BEADS_SCHEMA_V1,
                "operation": operation,
                "error": error,
            }),
            error
                .cleanup_warning()
                .as_ref()
                .map(cleanup_diagnostic)
                .into_iter()
                .collect(),
        )?;
    } else {
        if let Some(warning) = error.cleanup_warning() {
            eprintln!("{}: {}", warning.code, escape_human_text(&warning.message));
        }
        eprintln!(
            "{}",
            human_bead_error(error).map_err(|error| CommandError::usage(error.into()))?
        );
    }
    Ok(exit_code)
}

/// Present the library's canonical error envelope without duplicating its recovery rules.
fn human_bead_error(error: &BeadComposeError) -> Result<String, serde_json::Error> {
    let envelope = serde_json::to_value(error)?;
    let mut output = format!(
        "{}: {}",
        error.code(),
        escape_human_text(&error.to_string())
    );
    if let BeadComposeError::ActiveRegistryResolutionFailed {
        source: Some(source),
        ..
    } = error
    {
        output.push_str("\nCause: ");
        output.push_str(&escape_human_text(&source.to_string()));
    }
    output.push_str(&human_error_fields(&envelope));
    Ok(output)
}

fn human_error_fields(envelope: &serde_json::Value) -> String {
    let mut output = String::new();
    if let Some(fields) = envelope.as_object() {
        for (name, value) in fields {
            if matches!(name.as_str(), "code" | "message") || value.is_null() {
                continue;
            }
            output.push('\n');
            output.push_str(name);
            output.push_str(": ");
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            output.push_str(&escape_human_text(&text));
        }
    }
    output
}

fn print_human_receipt(
    receipt: &BeadComposeReceipt,
    diagnostics: &[serde_json::Value],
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
        crate::checked_println!(
            "{}",
            human_error_fields(diagnostic).trim_start_matches('\n')
        );
    }
    for command in missing_edge_recovery_commands(receipt) {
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

fn missing_edge_recovery_commands(
    receipt: &BeadComposeReceipt,
) -> impl Iterator<Item = String> + '_ {
    sc_composer_beads::error::missing_edge_commands(&receipt.missing_edges).into_iter()
}

#[cfg(test)]
mod tests {
    use super::{human_bead_error, missing_edge_recovery_commands};
    use sc_composer_beads::{
        BeadComposeError, BeadComposeReceipt, BeadId, GraphConflictReason, GraphDependencyType,
        GraphIdField, MissingEdge,
    };
    use serde_json::json;

    #[test]
    fn direct_io_errors_keep_cli_exit_classification() {
        use std::io;
        let staging = BeadComposeError::DirectStagingFailed {
            path: "file".into(),
            source: Box::new(io::Error::other("failure")),
        };
        let snapshot = BeadComposeError::DirectSnapshotFailed {
            path: "missing".into(),
            source: Box::new(io::Error::other("failure")),
        };
        assert_eq!(super::bead_error_exit_code(&staging), 2);
        assert_eq!(super::bead_error_exit_code(&snapshot), 2);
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
                missing_edge_recovery_commands(&receipt).collect::<Vec<_>>(),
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
        let commands: Vec<_> = missing_edge_recovery_commands(&receipt).collect();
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
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", &format!("printf '%s\\0' {arguments}")])
                .env("LC_ALL", "C.UTF-8")
                .output()
                .expect("POSIX sh printf");
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, format!("{from}\0{to}\0").into_bytes());
        }
    }

    #[test]
    fn cleanup_error_keeps_primary_payload_and_exit_status() {
        let original = BeadComposeError::BdUnavailable {
            executable: "bd".into(),
        };
        let original_code = original.code();
        let original_exit = super::bead_error_exit_code(&original);
        let error = BeadComposeError::CleanupFailed {
            error: Box::new(original),
            path: "staging".into(),
            cleanup: std::io::Error::other("controlled failure"),
        };
        let warnings: Vec<_> = error
            .cleanup_warning()
            .as_ref()
            .map(super::cleanup_diagnostic)
            .into_iter()
            .collect();
        let serialized =
            crate::json_output::serialize(serde_json::json!({"error": &error}), warnings).unwrap();
        let envelope: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        assert_eq!(envelope["payload"]["error"]["code"], original_code);
        assert_eq!(super::bead_error_exit_code(&error), original_exit);
        assert_eq!(
            envelope["diagnostics"][0]["code"],
            "WARN_BEADS_STAGING_CLEANUP"
        );
    }

    #[test]
    fn cleanup_warning_is_the_only_added_json_diagnostic() {
        let warnings = vec![
            serde_json::json!({"code": "WARN_BEADS_STAGING_CLEANUP", "message": "cleanup denied"}),
            serde_json::json!({"code": "UNRELATED", "message": "not in this scope"}),
        ];
        let diagnostics = super::cleanup_diagnostics_json(&warnings);
        let serialized =
            crate::json_output::serialize(serde_json::json!({"outcome": "succeeded"}), diagnostics)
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
            BeadComposeError::GraphEdgeMissing {
                edges: vec![MissingEdge {
                    from: BeadId::new("parent.build").unwrap(),
                    to: BeadId::new("parent.test").unwrap(),
                    kind: GraphDependencyType::try_from("blocks".to_owned()).unwrap(),
                }],
            },
            BeadComposeError::GraphConflict {
                id: BeadId::new("parent.build").unwrap(),
                reason: GraphConflictReason::NotOwned,
            },
            BeadComposeError::GraphScopeMismatch {
                field: GraphIdField::Parent,
                value: "other-parent".into(),
            },
            BeadComposeError::RequestReadFailed {
                path: "missing-request.json".into(),
                source: std::io::Error::from(std::io::ErrorKind::NotFound),
            },
            BeadComposeError::GraphReadFailed {
                command: vec!["bd".into(), "show".into(), "parent".into()],
                status: Some(7),
                cause: "malformed JSON from bd".into(),
            },
        ];
        for error in errors {
            let envelope = serde_json::to_value(&error).unwrap();
            let human = human_bead_error(&error).unwrap();
            assert!(human.contains(error.code()));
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
        let error = BeadComposeError::UnknownSchema {
            actual: "future".into(),
        };
        assert!(human_bead_error(&error).unwrap().contains(error.code()));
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
        let error = BeadComposeError::GraphScopeMismatch {
            field: GraphIdField::Parent,
            value: "item\u{7}\u{202e}\u{200b}\u{feff}\u{2028}\u{2029}\u{00ad}".into(),
        };

        let first_line = human_bead_error(&error).unwrap();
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
