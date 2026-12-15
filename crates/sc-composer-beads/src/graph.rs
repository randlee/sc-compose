//! Shared read/validate/plan/apply engine for attach and by-path pour.

mod apply;
mod plan;
mod repour;
mod validate;

use crate::contract::{
    BeadComposeReceipt, BeadComposeRequest, BeadEdgeAction, BeadGraph, BeadGraphMode, BeadId,
    BeadNodeAction, BeadOperation, BeadOutcome, BeadPourMode, BeadStage, BeadStageOutcome,
    BeadStageReceipt, GraphDependencyType,
};
use crate::error::{BeadComposeError, messages, short_cause};
use crate::execute::{NormalizedRequest, ReceiptDraft, process_receipt};
use crate::paths::{Presented, public_path_buf, public_path_display};
use crate::runner::{CommandSpec, ProcessOutput, ProcessRunner};
use crate::snapshot::InputSnapshot;
use plan::{GraphPlan, PendingCreate, PlanKey};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub(crate) fn is_attach(operation: BeadOperation) -> bool {
    matches!(
        operation,
        BeadOperation::PreviewAttach | BeadOperation::Attach
    )
}

pub(crate) fn execute(
    request: &BeadComposeRequest,
    runner: &dyn ProcessRunner,
    normalized: &NormalizedRequest,
    formula_input: &InputSnapshot,
    bd: PathBuf,
    staging: (
        Vec<BeadStageReceipt>,
        Option<crate::revision::UncommittedPolicy>,
        bool,
    ),
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let (stages, policy, compare_only) = staging;
    let attach = is_attach(request.operation);
    let stage = operation_stage(request.operation);
    let mut runtime = Runtime {
        runner,
        normalized,
        bd,
        stage: if attach { BeadStage::Validate } else { stage },
        stages,
        policy,
        compare_only,
        applied_changes: Vec::new(),
    };
    let result = match graph_plan_path(&runtime) {
        Ok(_) => run(
            request,
            normalized.advanced,
            &mut runtime,
            formula_input,
            stage,
        ),
        Err(error) => {
            runtime.stage = stage;
            Err(error)
        }
    };
    let missing_edges = match &result {
        Err(BeadComposeError::GraphEdgeMissing { edges }) => edges.clone(),
        _ => Vec::new(),
    };
    let (graph, outcome) = match result {
        Ok(graph) => (Some(graph), BeadOutcome::Succeeded),
        Err(error) => {
            if policy.is_some()
                && matches!(
                    error,
                    BeadComposeError::GraphPlanChanged { .. }
                        | BeadComposeError::GraphPlanPathInvalid { .. }
                        | BeadComposeError::GraphDirty
                        | BeadComposeError::GraphDirtyUnknown { .. }
                        | BeadComposeError::GraphApplyPartial { .. }
                )
            {
                return Err(error);
            }
            if is_phase_r_process_error(&error) {
                return Err(error);
            }
            runtime.record_error(&error);
            diagnostics(&error);
            (None, classify(&error))
        }
    };
    let mut result =
        ReceiptDraft::new(request, normalized.rendered_formula.clone(), runtime.stages)
            .finish(outcome);
    result.graph = graph;
    result.missing_edges = missing_edges;
    result.pour_mode = (graph_mode_is_pour(request)).then_some(BeadPourMode::Graph);
    crate::paths::present_snapshot_paths(
        &mut result.stages,
        formula_input.path(),
        &normalized.rendered_formula,
    );
    Ok(result)
}

fn operation_stage(operation: BeadOperation) -> BeadStage {
    match operation {
        BeadOperation::PreviewAttach => BeadStage::PreviewAttach,
        BeadOperation::Attach => BeadStage::Attach,
        BeadOperation::Repour | BeadOperation::PreviewRepour => BeadStage::Repour,
        BeadOperation::PreviewPour => BeadStage::PreviewPour,
        _ => BeadStage::Pour,
    }
}

/// An execution failure is `Failed`; every other graph error is a refusal.
fn classify(error: &BeadComposeError) -> BeadOutcome {
    let code = error.code().to_owned();
    if matches!(
        error,
        BeadComposeError::GraphReadFailed { .. }
            | BeadComposeError::GraphApplyFailed { .. }
            | BeadComposeError::GraphApplyPartial { .. }
            | BeadComposeError::GraphApplyUnconfirmed { .. }
            | BeadComposeError::CookFailed { .. }
            | BeadComposeError::RenderFailed { .. }
    ) {
        BeadOutcome::Failed { code }
    } else {
        BeadOutcome::Refused { code }
    }
}

fn graph_mode_is_pour(request: &BeadComposeRequest) -> bool {
    !(is_attach(request.operation) || request.operation.is_repour() && request.ref_.is_some())
}

fn is_phase_r_process_error(error: &BeadComposeError) -> bool {
    // An output outside `working_directory` is a request error for every
    // operation, never a receipt.
    matches!(
        error,
        BeadComposeError::BdUnavailable { .. }
            | BeadComposeError::ProcessCaptureFailed { .. }
            | BeadComposeError::ProcessArgumentInvalid { .. }
            | BeadComposeError::ProcessOutputLimitExceeded { .. }
            | BeadComposeError::OutputOutsideWorkingDirectory { .. }
    )
}

fn run(
    request: &BeadComposeRequest,
    advanced: bool,
    runtime: &mut Runtime<'_>,
    formula_input: &InputSnapshot,
    stage: BeadStage,
) -> Result<BeadGraph, BeadComposeError> {
    validate::scope(request)?;
    let rendered = formula_input.read()?;
    // Validate UTF-8 before handing bytes to bd's parser.
    std::str::from_utf8(&rendered)
        .map_err(|_error| validate::unsupported(crate::GraphFormulaUnsupportedReason::NotUtf8))?;
    let args = vec![
        "cook".into(),
        public_path_display(formula_input.path()),
        "--json".into(),
    ];
    let output = runtime.invoke(args)?;
    let paths = Presented::paths(formula_input.path(), &runtime.normalized.rendered_formula);
    // Map the private snapshot path to its public source before the typed
    // cause exists; the raw output is only parsed, never reported.
    if output.exit_status != Some(0) {
        let presented = paths.output(&output);
        return Err(BeadComposeError::CookFailed {
            exit_status: output.exit_status,
            cause: process_failure_cause(&presented),
        });
    }
    let cooked =
        serde_json::from_str(&output.stdout).map_err(|error| BeadComposeError::CookFailed {
            exit_status: output.exit_status,
            cause: short_cause(&paths.text(&error.to_string())),
        })?;
    let mode = if graph_mode_is_pour(request) {
        BeadGraphMode::Pour
    } else {
        BeadGraphMode::Attach
    };
    let validated = validate::validate(request, cooked, &rendered, mode)?;
    runtime.stage = stage;
    // A repour always carries ownership provenance v2; it never takes bd's
    // missing-edge repair route.
    let advanced = advanced || request.operation.is_repour();
    execute_revision_plan(request.operation, &validated, advanced, runtime)
}

fn execute_revision_plan(
    operation: BeadOperation,
    validated: &validate::ValidatedGraph,
    advanced: bool,
    runtime: &mut Runtime<'_>,
) -> Result<BeadGraph, BeadComposeError> {
    let plan = plan::plan(validated, advanced, runtime).map_err(|error| {
        if runtime.compare_only
            && let BeadComposeError::GraphEdgeConflict {
                from,
                to,
                existing,
                requested,
            } = error
        {
            return BeadComposeError::GraphPlanChanged {
                reason: crate::GraphConflictReason::PlanChanged,
                changes: vec![crate::GraphChange::EdgeTypeChange {
                    from,
                    to,
                    before: existing,
                    after: requested,
                }],
            };
        }
        error
    })?;
    check_revision_preflight(operation, &plan, runtime)?;
    let graph = execute_plan(operation, plan, runtime)?;
    if operation == BeadOperation::Repour && changed(&graph) {
        confirm_readback(validated, advanced, &graph, runtime).map_err(|error| {
            BeadComposeError::GraphApplyPartial {
                details: Box::new(crate::GraphApplyPartial {
                    applied: runtime.applied_changes.clone(),
                    pending: Vec::new(),
                    failed_operation: "read-back".into(),
                    outcome_uncertain: true,
                    cause_code: error.code().into(),
                    cause: error.to_string(),
                }),
            }
        })?;
    }
    Ok(graph)
}
fn check_revision_preflight(
    operation: BeadOperation,
    plan: &GraphPlan,
    runtime: &mut Runtime<'_>,
) -> Result<(), BeadComposeError> {
    if runtime.compare_only {
        let graph = match plan {
            GraphPlan::Noop(graph) => graph,
            GraphPlan::Create(pending) => &pending.graph,
        };
        let changes = crate::revision::actionable_changes(graph);
        if !changes.is_empty() {
            return Err(BeadComposeError::GraphPlanChanged {
                reason: crate::GraphConflictReason::PlanChanged,
                changes,
            });
        }
    } else if matches!(
        operation,
        BeadOperation::Repour | BeadOperation::PreviewRepour
    ) {
        check_dirty(runtime)?;
    }
    Ok(())
}

/// Probe the entire database via bd; unsupported or malformed output is unknown.
/// bd 1.3.1 embedded mode has no `bd sql`, so its database state is unknown
/// after the probe fails and repour reports `DIRTY_UNKNOWN`.
fn check_dirty(runtime: &mut Runtime<'_>) -> Result<(), BeadComposeError> {
    if runtime.policy == Some(crate::revision::UncommittedPolicy::Allow) {
        return Ok(());
    }
    let output = runtime.invoke(vec![
        "sql".into(),
        "--readonly".into(),
        "SELECT table_name, staged, status FROM dolt_status".into(),
        "--json".into(),
    ])?;
    let unknown = |error: BeadComposeError| BeadComposeError::GraphDirtyUnknown {
        cause_code: error.code().into(),
        cause: error.to_string(),
    };
    if output.exit_status != Some(0) {
        let error = runtime.read_error(output.exit_status, output.diagnostic());
        return Err(unknown(error));
    }
    let rows: Vec<Value> = serde_json::from_str(&output.stdout).map_err(|cause| {
        let error = runtime.read_error(output.exit_status, &cause.to_string());
        unknown(error)
    })?;
    if rows.is_empty() {
        Ok(())
    } else {
        Err(BeadComposeError::GraphDirty)
    }
}

fn execute_plan(
    operation: BeadOperation,
    plan: GraphPlan,
    runtime: &mut Runtime<'_>,
) -> Result<BeadGraph, BeadComposeError> {
    match plan {
        GraphPlan::Noop(graph) => Ok(graph),
        GraphPlan::Create(pending) => {
            if matches!(
                operation,
                BeadOperation::PreviewAttach
                    | BeadOperation::PreviewPour
                    | BeadOperation::PreviewRepour
            ) {
                pending.preview(runtime)
            } else {
                pending.apply(runtime)
            }
        }
    }
}

/// Say how far a repour got when one of its writes failed.
///
/// Only a repour writes more than once, so a single-write apply is reported
/// exactly as before.
fn with_progress(error: BeadComposeError, applied: usize, total: usize) -> BeadComposeError {
    match error {
        BeadComposeError::GraphApplyFailed {
            command,
            status,
            cause,
        } if total > 1 => BeadComposeError::GraphApplyFailed {
            command,
            status,
            cause: sc_composer::msg!(
                crate::error::messages::APPLY_PARTIAL_WRITES,
                cause,
                applied,
                total,
                total - applied
            ),
        },
        error => error,
    }
}

fn take_changes(
    pending: &mut Vec<crate::GraphChange>,
    applied: &mut Vec<crate::GraphChange>,
    predicate: impl Fn(&crate::GraphChange) -> bool,
) {
    let (taken, rest): (Vec<_>, Vec<_>) = std::mem::take(pending).into_iter().partition(predicate);
    applied.extend(taken);
    *pending = rest;
}

fn partial_error(
    error: BeadComposeError,
    applied: &[crate::GraphChange],
    pending: &[crate::GraphChange],
    prior_stages: Option<usize>,
    count: usize,
    total: usize,
    runtime: &Runtime<'_>,
) -> BeadComposeError {
    if runtime.stage != BeadStage::Repour {
        return with_progress(error, count, total);
    }
    // A failure before invocation is certain, but must retain prior progress.
    let outcome_uncertain = matches!(
        error,
        BeadComposeError::GraphApplyFailed { .. }
            | BeadComposeError::GraphApplyUnconfirmed { .. }
            | BeadComposeError::ProcessOutputLimitExceeded { .. }
            | BeadComposeError::ProcessCaptureFailed { .. }
    );
    if !outcome_uncertain && count == 0 {
        return error;
    }
    BeadComposeError::GraphApplyPartial {
        details: Box::new(crate::GraphApplyPartial {
            applied: applied.to_vec(),
            pending: pending.to_vec(),
            failed_operation: failed_operation(runtime, prior_stages),
            outcome_uncertain,
            cause_code: error.code().into(),
            cause: match &error {
                BeadComposeError::GraphApplyFailed { cause, .. }
                | BeadComposeError::GraphApplyUnconfirmed { cause, .. } => cause.clone(),
                _ => error.to_string(),
            },
        }),
    }
}

fn failed_operation(runtime: &Runtime<'_>, prior_stages: Option<usize>) -> String {
    let stage =
        prior_stages.map_or_else(|| runtime.stages.last(), |index| runtime.stages.get(index));
    stage.map_or_else(
        || messages::APPLY_CREATE_STEP.to_owned(),
        |stage| {
            stage
                .argv
                .iter()
                .map(|arg| crate::error::shell_quote(arg))
                .collect::<Vec<_>>()
                .join(" ")
        },
    )
}

/// Run one bd write, reporting a non-zero exit as an apply failure.
fn write(runtime: &mut Runtime<'_>, args: Vec<String>) -> Result<(), BeadComposeError> {
    let output = runtime.invoke(args)?;
    if output.exit_status == Some(0) {
        return Ok(());
    }
    Err(BeadComposeError::GraphApplyFailed {
        command: runtime.last_argv(),
        status: output.exit_status,
        cause: short_cause(&process_failure_cause(&output)),
    })
}

/// Whether an applied graph wrote anything.
fn changed(graph: &BeadGraph) -> bool {
    graph.nodes.iter().any(|node| {
        matches!(
            node.action,
            BeadNodeAction::Created | BeadNodeAction::Updated
        )
    }) || graph.changes.iter().any(|change| {
        matches!(
            change,
            crate::GraphChange::RemoveInternalEdge { .. }
                | crate::GraphChange::MarkRemovedNode { .. }
        )
    }) || graph
        .edges
        .iter()
        .any(|edge| edge.action == BeadEdgeAction::Added)
}

/// Read the stored graph back and require that nothing is left to apply.
fn confirm_readback(
    validated: &validate::ValidatedGraph,
    advanced: bool,
    graph: &BeadGraph,
    runtime: &mut Runtime<'_>,
) -> Result<(), BeadComposeError> {
    let readback = plan::plan(validated, advanced, runtime).map_err(|error| match error {
        BeadComposeError::GraphReadFailed {
            command,
            status,
            cause,
        } => BeadComposeError::GraphApplyFailed {
            command,
            status,
            cause: sc_composer::msg!(crate::error::messages::READBACK_FAILED, cause),
        },
        error => error,
    })?;
    match readback {
        GraphPlan::Noop(_) => Ok(()),
        GraphPlan::Create(_) => Err(BeadComposeError::GraphApplyUnconfirmed {
            command: Vec::new(),
            cause: crate::error::messages::READBACK_DIFFERS.into(),
            ids: graph.known_ids().into_iter().collect(),
        }),
    }
}

struct Runtime<'a> {
    runner: &'a dyn ProcessRunner,
    normalized: &'a NormalizedRequest,
    bd: PathBuf,
    stage: BeadStage,
    stages: Vec<BeadStageReceipt>,
    policy: Option<crate::revision::UncommittedPolicy>,
    compare_only: bool,
    applied_changes: Vec<crate::GraphChange>,
}

impl Runtime<'_> {
    fn invoke(&mut self, args: Vec<String>) -> Result<ProcessOutput, BeadComposeError> {
        self.invoke_presenting(args, None)
    }

    fn invoke_presenting(
        &mut self,
        args: Vec<String>,
        source: Option<&Presented>,
    ) -> Result<ProcessOutput, BeadComposeError> {
        let present_text =
            |text: &str| source.map_or_else(|| text.to_owned(), |paths| paths.text(text));
        let spec = CommandSpec {
            executable: self.bd.clone(),
            args,
            working_directory: self.normalized.working_directory.clone(),
        };
        let attempted = self.runner.run_graph(&spec);
        let mut presented_spec = spec.clone();
        for argument in &mut presented_spec.args {
            *argument = present_text(argument);
        }
        let output = attempted.map_err(|error| {
            let stderr = present_text(&error.to_string());
            let failure = crate::runner::classify_process_error(
                error,
                self.stage,
                &self.bd,
                Some(stderr.clone()),
                false,
            );
            self.stages.push(process_receipt(
                self.stage,
                &presented_spec,
                &ProcessOutput {
                    exit_status: None,
                    stdout: String::new(),
                    stderr,
                    elapsed: Duration::ZERO,
                },
                BeadStageOutcome::Failed {
                    code: failure.code().into(),
                },
            ));
            failure
        })?;
        // Normalize complete streams before receipt excerpts truncate them,
        // retaining the original stdout for semantic response parsing.
        let presented_output = source.map_or_else(|| output.clone(), |paths| paths.output(&output));
        self.stages.push(process_receipt(
            self.stage,
            &presented_spec,
            &presented_output,
            BeadStageOutcome::Succeeded,
        ));
        Ok(output)
    }

    fn read_error(&self, status: Option<i32>, cause: &str) -> BeadComposeError {
        BeadComposeError::GraphReadFailed {
            command: self.last_argv(),
            status,
            cause: short_cause(cause),
        }
    }

    fn last_argv(&self) -> Vec<String> {
        self.stages
            .last()
            .map_or_else(Vec::new, |stage| stage.argv.clone())
    }

    fn record_error(&mut self, error: &BeadComposeError) {
        let record = |stage: &mut crate::BeadStageReceipt| {
            stage.outcome = BeadStageOutcome::Failed {
                code: error.code().into(),
            };
            if !stage.stderr_excerpt.is_empty() {
                stage.stderr_excerpt.push('\n');
            }
            stage.stderr_excerpt.push_str(&error.to_string());
        };
        if let Some(stage) = self.stages.last_mut()
            && stage.stage == self.stage
        {
            record(stage);
        } else {
            let mut stage = BeadStageReceipt::no_process(
                self.stage,
                BeadStageOutcome::Succeeded,
                String::new(),
            );
            record(&mut stage);
            self.stages.push(stage);
        }
    }
}

// This is the sole recognition point for bd's all-ids-missing response.
fn all_missing(output: &ProcessOutput) -> bool {
    output.exit_status == Some(1)
        && serde_json::from_str::<Value>(&output.stdout)
            .ok()
            .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_owned))
            .is_some_and(|s| s == "no issues found matching the provided IDs")
}

fn process_failure_cause(output: &ProcessOutput) -> String {
    let diagnostic = output.diagnostic();
    if let Ok(value) = serde_json::from_str::<Value>(diagnostic)
        && let Some(cause) = value.get("error").and_then(Value::as_str)
    {
        return short_cause(cause);
    }
    short_cause(diagnostic)
}

impl Runtime<'_> {
    fn issues(&mut self, ids: &[BeadId]) -> Result<BTreeMap<BeadId, Value>, BeadComposeError> {
        // bd prints a not-found diagnostic for each absent id. Keep every
        // show invocation bounded while retaining the existing stream caps.
        const SHOW_BATCH_SIZE: usize = 64;
        let mut found = BTreeMap::new();
        for ids in ids.chunks(SHOW_BATCH_SIZE) {
            let mut args = vec!["show".into(), "--json".into()];
            args.push("--".into());
            args.extend(ids.iter().map(ToString::to_string));
            let output = self.invoke(args)?;
            if all_missing(&output) {
                continue;
            }
            for (id, row) in self.read_rows(&output, crate::error::messages::SHOW_ROW_NO_ID)? {
                if !ids.contains(&id) || found.insert(id, row).is_some() {
                    return Err(self.read_error(
                        output.exit_status,
                        crate::error::messages::SHOW_UNEXPECTED_ID,
                    ));
                }
            }
        }
        Ok(found)
    }

    fn children(&mut self, root: &BeadId) -> Result<BTreeMap<BeadId, Value>, BeadComposeError> {
        let output = self.invoke(vec![
            "children".into(),
            "--json".into(),
            "--".into(),
            root.to_string(),
        ])?;
        Ok(self
            .read_rows(&output, crate::error::messages::CHILDREN_ROW_NO_ID)?
            .into_iter()
            .collect())
    }

    fn read_rows(
        &self,
        output: &ProcessOutput,
        invalid_id: &str,
    ) -> Result<Vec<(BeadId, Value)>, BeadComposeError> {
        if output.exit_status != Some(0) {
            return Err(self.read_error(output.exit_status, &process_failure_cause(output)));
        }
        let rows: Vec<Value> = serde_json::from_str(&output.stdout).map_err(|error| {
            self.read_error(output.exit_status, &short_cause(&error.to_string()))
        })?;
        rows.into_iter()
            .map(|row| {
                let id = row
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| BeadId::new(id).ok())
                    .ok_or_else(|| self.read_error(output.exit_status, invalid_id))?;
                Ok((id, row))
            })
            .collect()
    }

    fn dependencies_in_direction(
        &mut self,
        id: &BeadId,
        direction: &str,
    ) -> Result<Vec<(BeadId, GraphDependencyType)>, BeadComposeError> {
        let mut args = vec!["dep".into(), "list".into()];
        if self.stage == BeadStage::Repour || direction == "up" {
            args.push(format!("--direction={direction}"));
        }
        args.extend(["--json".into(), "--".into(), id.to_string()]);
        let output = self.invoke(args)?;
        self.read_rows(&output, crate::error::messages::DEP_LIST_INVALID_ID)?
            .into_iter()
            .map(|(id, row)| {
                let kind = row
                    .get("dependency_type")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        self.read_error(
                            output.exit_status,
                            crate::error::messages::DEP_LIST_NO_TYPE,
                        )
                    })?;
                let kind = GraphDependencyType::try_from(kind.to_owned()).map_err(|error| {
                    self.read_error(output.exit_status, &short_cause(&error.to_string()))
                })?;
                Ok((id, kind))
            })
            .collect()
    }
}

fn graph_plan_path(runtime: &Runtime<'_>) -> Result<(PathBuf, PathBuf), BeadComposeError> {
    let mut path = runtime
        .normalized
        .rendered_formula
        .as_os_str()
        .to_os_string();
    path.push(".graph.json");
    let path = PathBuf::from(path);
    let public_path = public_path_buf(&path);
    let parent = path
        .parent()
        .and_then(|p| fs::canonicalize(p).ok())
        .ok_or_else(|| BeadComposeError::GraphPlanPathInvalid {
            path: public_path.clone(),
            rule: crate::error::messages::PLAN_PARENT_MISSING.into(),
        })?;
    if !parent.starts_with(&runtime.normalized.working_directory) {
        return Err(BeadComposeError::OutputOutsideWorkingDirectory { path: public_path });
    }
    crate::render::validate_output_destination(&path).map_err(graph_plan_path_error)?;
    Ok((path, public_path))
}

fn graph_plan_path_error(error: BeadComposeError) -> BeadComposeError {
    match error {
        BeadComposeError::OutputPathInvalid { path, rule } => {
            BeadComposeError::GraphPlanPathInvalid { path, rule }
        }
        BeadComposeError::OutputPathSymlink { path } => BeadComposeError::GraphPlanPathInvalid {
            path,
            rule: crate::error::messages::PLAN_SYMLINK.into(),
        },
        error => error,
    }
}

#[cfg(test)]
mod presentation_tests {
    use super::*;
    use std::io;
    use std::path::Path;

    #[test]
    fn capture_failure_after_spawn_is_not_bd_unavailable() {
        struct FailedCapture;
        impl ProcessRunner for FailedCapture {
            fn run(&self, _: &CommandSpec) -> io::Result<ProcessOutput> {
                Err(crate::runner::controlled_capture_failure())
            }
        }
        let normalized = NormalizedRequest {
            allowed_roots: Vec::new(),
            working_directory: "workspace".into(),
            template: "workspace/plan.j2".into(),
            rendered_formula: "workspace/plan.toml".into(),
            advanced: true,
        };
        let mut runtime = Runtime {
            runner: &FailedCapture,
            normalized: &normalized,
            bd: "bd".into(),
            stage: BeadStage::Repour,
            stages: Vec::new(),
            policy: None,
            compare_only: false,
            applied_changes: Vec::new(),
        };
        let graph_error = runtime
            .invoke_presenting(vec!["status".into()], None)
            .unwrap_err();
        assert_eq!(
            runtime.stages[0].outcome,
            BeadStageOutcome::Failed {
                code: "BEADS_BD_CAPTURE_FAILED".into()
            }
        );
        assert!(
            std::error::Error::source(&graph_error)
                .unwrap()
                .to_string()
                .contains("controlled capture failure")
        );
        let spec = CommandSpec {
            executable: "bd".into(),
            args: vec!["cook".into()],
            working_directory: "workspace".into(),
        };
        let error = crate::execute::run_stage_with_output(
            &FailedCapture,
            crate::execute::StageFailure::Cook,
            &spec,
            &mut Vec::new(),
        )
        .unwrap_err();
        assert_eq!(
            (graph_error.code(), error.code()),
            ("BEADS_BD_CAPTURE_FAILED", "BEADS_BD_CAPTURE_FAILED")
        );
        assert!(
            std::error::Error::source(&error)
                .unwrap()
                .to_string()
                .contains("controlled capture failure")
        );
    }

    #[test]
    fn first_repour_write_capture_failure_has_uncertain_outcome() {
        struct NeverRun;
        impl ProcessRunner for NeverRun {
            fn run(&self, _: &CommandSpec) -> io::Result<ProcessOutput> {
                unreachable!()
            }
        }
        let normalized = NormalizedRequest {
            allowed_roots: Vec::new(),
            working_directory: "workspace".into(),
            template: "workspace/plan.j2".into(),
            rendered_formula: "workspace/plan.toml".into(),
            advanced: true,
        };
        let mut attempted = BeadStageReceipt::no_process(
            BeadStage::Repour,
            BeadStageOutcome::Failed {
                code: "BEADS_BD_CAPTURE_FAILED".into(),
            },
            String::new(),
        );
        attempted.argv = vec!["bd".into(), "update".into()];
        let runtime = Runtime {
            runner: &NeverRun,
            normalized: &normalized,
            bd: "bd".into(),
            stage: BeadStage::Repour,
            stages: vec![attempted],
            policy: None,
            compare_only: false,
            applied_changes: Vec::new(),
        };
        let failure = BeadComposeError::ProcessCaptureFailed {
            executable: "bd".into(),
            source: Box::new(crate::runner::controlled_capture_failure()),
        };
        let pending = [crate::GraphChange::AddNode {
            step: crate::StepId::new("first").unwrap(),
        }];
        let error = partial_error(failure, &[], &pending, None, 0, 1, &runtime);
        let BeadComposeError::GraphApplyPartial { details } = error else {
            panic!("expected uncertain partial write")
        };
        assert!(details.outcome_uncertain);
        assert_eq!(details.pending, pending);
        assert!(details.to_string().contains("0 confirmed changes applied"));
        assert!(details.to_string().contains("write outcome uncertain"));
        assert_eq!(details.cause_code, "BEADS_BD_CAPTURE_FAILED");
        assert_eq!(details.failed_operation, "'bd' 'update'");
        assert!(details.cause.contains("controlled capture failure"));
    }

    #[test]
    fn partial_create_failure_names_create_when_no_stage_was_recorded() {
        struct NeverRun;
        impl ProcessRunner for NeverRun {
            fn run(&self, _: &CommandSpec) -> io::Result<ProcessOutput> {
                unreachable!()
            }
        }
        let normalized = NormalizedRequest {
            allowed_roots: Vec::new(),
            working_directory: "workspace".into(),
            template: "workspace/plan.j2".into(),
            rendered_formula: "workspace/plan.toml".into(),
            advanced: true,
        };
        let mut removal = BeadStageReceipt::no_process(
            BeadStage::Repour,
            BeadStageOutcome::Succeeded,
            String::new(),
        );
        removal.argv = vec!["bd".into(), "dep".into(), "remove".into()];
        let runtime = Runtime {
            runner: &NeverRun,
            normalized: &normalized,
            bd: "bd".into(),
            stage: BeadStage::Repour,
            stages: vec![removal],
            policy: None,
            compare_only: false,
            applied_changes: Vec::new(),
        };
        let applied = [crate::GraphChange::RemoveInternalEdge {
            from: BeadId::new("proj-1").unwrap(),
            to: BeadId::new("proj-2").unwrap(),
            kind: GraphDependencyType::ParentChild,
        }];
        let pending = [crate::GraphChange::AddNode {
            step: crate::StepId::new("new").unwrap(),
        }];
        let error = BeadComposeError::ProcessCaptureFailed {
            executable: "bd".into(),
            source: Box::new(crate::runner::controlled_capture_failure()),
        };

        let BeadComposeError::GraphApplyPartial { details } =
            partial_error(error, &applied, &pending, Some(1), 1, 2, &runtime)
        else {
            panic!("expected partial create failure")
        };
        assert_eq!(details.failed_operation, messages::APPLY_CREATE_STEP);
    }

    #[test]
    fn dirty_probe_preserves_spawn_argument_and_output_limit_error_types() {
        struct Failure(u8);
        impl ProcessRunner for Failure {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                assert_eq!(
                    spec.args,
                    [
                        "sql",
                        "--readonly",
                        "SELECT table_name, staged, status FROM dolt_status",
                        "--json"
                    ]
                );
                Err(match self.0 {
                    0 => io::Error::new(io::ErrorKind::NotFound, "missing bd"),
                    1 => io::Error::new(io::ErrorKind::InvalidInput, "invalid argument"),
                    _ => crate::runner::process_output_limit_error(),
                })
            }
        }
        let normalized = NormalizedRequest {
            allowed_roots: Vec::new(),
            working_directory: "workspace".into(),
            template: "workspace/plan.j2".into(),
            rendered_formula: "workspace/plan.toml".into(),
            advanced: true,
        };
        for (kind, code) in [
            (0, "BEADS_BD_UNAVAILABLE"),
            (1, "BEADS_PROCESS_ARGUMENT_INVALID"),
            (2, "BEADS_PROCESS_OUTPUT_LIMIT"),
        ] {
            let failure = Failure(kind);
            let mut runtime = Runtime {
                runner: &failure,
                normalized: &normalized,
                bd: "bd".into(),
                stage: BeadStage::Repour,
                stages: Vec::new(),
                policy: Some(crate::UncommittedPolicy::Refuse),
                compare_only: false,
                applied_changes: Vec::new(),
            };
            let error = check_dirty(&mut runtime).unwrap_err();
            assert_eq!(error.code(), code);
            assert_eq!(
                runtime.stages[0].outcome,
                BeadStageOutcome::Failed { code: code.into() }
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn graph_plan_symlink_error_has_plan_path_diagnostic() {
        use crate::fs_fixture::temp_root;
        use std::os::unix::fs::symlink;

        let root = temp_root("graph-plan-symlink");
        let target = root.join("target");
        let path = root.join("formula.formula.toml.graph.json");
        fs::write(&target, "untouched").unwrap();
        symlink(&target, &path).unwrap();

        let error = crate::render::validate_output_destination(&path)
            .map_err(graph_plan_path_error)
            .unwrap_err();
        let diagnostic = crate::BeadDiagnostic::refused(&error).unwrap();
        let wire = serde_json::to_value(diagnostic).unwrap();
        assert_eq!(wire["code"], "BEADS_OUTPUT_PATH_INVALID");
        assert_eq!(wire["details"]["field"], "graph_plan");
        assert_eq!(fs::read_to_string(&target).unwrap(), "untouched");
    }

    #[test]
    fn graph_plan_presentation_does_not_change_raw_response() {
        struct Response;
        impl ProcessRunner for Response {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                Ok(ProcessOutput {
                    exit_status: Some(0),
                    stdout: format!("{{\"source\":\"{}\"}}", spec.args[2]),
                    stderr: spec.args[2].clone(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let private = Path::new("/work/.sc-compose-input-123.json");
        let public = Path::new("/work/sample.formula.toml.graph.json");
        let normalized = NormalizedRequest {
            allowed_roots: Vec::new(),
            working_directory: "/work".into(),
            template: "/work/sample.formula.toml.j2".into(),
            rendered_formula: "/work/sample.formula.toml".into(),
            advanced: false,
        };
        let mut runtime = Runtime {
            runner: &Response,
            normalized: &normalized,
            bd: "fake-bd".into(),
            stage: BeadStage::Attach,
            stages: Vec::new(),
            policy: None,
            compare_only: false,
            applied_changes: Vec::new(),
        };
        let paths = Presented::paths(private, public);
        let output = runtime
            .invoke_presenting(
                vec![
                    "create".into(),
                    "--graph".into(),
                    private.to_string_lossy().into_owned(),
                ],
                Some(&paths),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&output.stdout).unwrap()["source"],
            private.to_string_lossy().as_ref()
        );
        assert_eq!(output.stderr, private.to_string_lossy());
        let wire = serde_json::to_string(&runtime.stages).unwrap();
        assert!(wire.contains(public.to_string_lossy().as_ref()));
        assert!(!wire.contains(".sc-compose-input-"));
    }

    #[test]
    fn graph_plan_invoke_error_preserves_public_stage_and_typed_message() {
        struct ArgumentFailure;
        impl ProcessRunner for ArgumentFailure {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                assert!(spec.args[2].contains(".sc-compose-input-"));
                Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid input {}", spec.args[2]),
                ))
            }
        }
        let private = Path::new("/work/.sc-compose-input-123.json");
        let public = Path::new("/work/sample.formula.toml.graph.json");
        let normalized = NormalizedRequest {
            allowed_roots: Vec::new(),
            working_directory: "/work".into(),
            template: "/work/sample.formula.toml.j2".into(),
            rendered_formula: "/work/sample.formula.toml".into(),
            advanced: false,
        };
        let mut runtime = Runtime {
            runner: &ArgumentFailure,
            normalized: &normalized,
            bd: "fake-bd".into(),
            stage: BeadStage::Attach,
            stages: Vec::new(),
            policy: None,
            compare_only: false,
            applied_changes: Vec::new(),
        };
        let paths = Presented::paths(private, public);
        let error = runtime
            .invoke_presenting(
                vec![
                    "create".into(),
                    "--graph".into(),
                    private.to_string_lossy().into_owned(),
                ],
                Some(&paths),
            )
            .unwrap_err();
        assert!(matches!(
            error,
            BeadComposeError::ProcessArgumentInvalid { .. }
        ));
        let wire = serde_json::to_string(&(error, runtime.stages)).unwrap();
        assert!(wire.contains(public.to_string_lossy().as_ref()), "{wire}");
        assert!(!wire.contains(".sc-compose-input-"), "{wire}");
    }
}
