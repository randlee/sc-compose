//! Render-to-`bd` operation staging.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::contract::{
    BEADS_SCHEMA_V1, BeadComposeReceipt, BeadComposeRequest, BeadExecutionOptions, BeadOperation,
    BeadOutcome, BeadRenderBy, BeadStage, BeadStageOutcome, BeadStageReceipt, PourAuthorization,
};
use crate::error::{BeadComposeError, short_cause};
use crate::paths::{Presented, public_path_buf, public_path_display};
use crate::render::{render_formula_with_options, validate_output_destination};
use crate::runner::{CommandSpec, ProcessOutput, ProcessRunner, StdProcessRunner};
use crate::snapshot::InputSnapshot;

const OUTPUT_EXCERPT_LIMIT: usize = 16 * 1024;

/// Execution dependencies and options for a Beads operation.
///
/// Omitted runner and diagnostics use the production runner and a no-op callback.
#[derive(Default)]
pub struct BeadExecution<'a> {
    /// Rendering options for this execution.
    pub options: BeadExecutionOptions,
    /// Explicit graph revision target and database safety policy.
    pub revision: Option<crate::GraphRevisionOptions>,
    /// Injected process runner, or the production runner when absent.
    pub runner: Option<&'a dyn ProcessRunner>,
    /// Receiver of typed execution diagnostics, including revision refusals.
    pub diagnostics: Option<&'a mut dyn FnMut(&BeadComposeError)>,
}

impl std::fmt::Debug for BeadExecution<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BeadExecution")
            .field("options", &self.options)
            .field("revision", &self.revision)
            .field("runner", &self.runner.is_some())
            .field("diagnostics", &self.diagnostics.is_some())
            .finish()
    }
}

/// Execute a Beads operation with its dependencies and optional revision target.
///
/// # Errors
/// Returns stable request or process errors. Execution refusals and process
/// failures return receipts; supplied diagnostics retain the typed causes.
pub fn execute(
    request: &BeadComposeRequest,
    execution: BeadExecution<'_>,
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let BeadExecution {
        options,
        revision,
        runner,
        diagnostics,
    } = execution;
    let runner = runner.unwrap_or(&StdProcessRunner);
    let mut ignore = |_: &BeadComposeError| {};
    let diagnostics = diagnostics.unwrap_or(&mut ignore);
    match revision {
        Some(revision) => execute_revision(request, &revision, &options, runner, diagnostics),
        None => execute_request(request, &options, runner, diagnostics),
    }
}

fn execute_revision(
    request: &BeadComposeRequest,
    options: &crate::GraphRevisionOptions,
    execution: &BeadExecutionOptions,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let mut request = request.clone();
    if matches!(
        request.operation,
        BeadOperation::Pour | BeadOperation::Repour
    ) && request.pour_authorization != Some(PourAuthorization::CreatePersistentBeads)
    {
        return Err(BeadComposeError::PourAuthorizationRequired);
    }
    let original_operation = request.operation;
    let compare_only = original_operation.is_pour();
    if compare_only {
        request.operation = BeadOperation::PreviewRepour;
    }
    if !request.operation.is_repour() {
        return Err(BeadComposeError::RequestDeserializationFailed {
            message: "graph revision requires pour, preview_pour, repour, or preview_repour".into(),
        });
    }
    match &options.target {
        crate::revision::ExistingGraphTarget::PourRoot(root) => {
            request.parent = Some(root.clone());
            request.ref_ = None;
        }
        crate::revision::ExistingGraphTarget::Attach { parent, reference } => {
            request.parent = Some(parent.clone());
            request.ref_ = Some(reference.clone());
        }
    }
    prepare_request(&mut request, execution)?;
    let mut result = execute_graph(
        &request,
        execution,
        runner,
        diagnostics,
        Some(options.uncommitted),
        compare_only,
    )?;
    result.operation = original_operation;
    Ok(result)
}

fn execute_request(
    request: &BeadComposeRequest,
    options: &BeadExecutionOptions,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let mut effective = request.clone();
    prepare_request(&mut effective, options)?;
    let request = &effective;
    if request.operation.is_attach() || request.operation.is_repour() {
        execute_graph(request, options, runner, diagnostics, None, false)
    } else {
        execute_formula(request, options, runner, diagnostics)
    }
}

#[cfg(test)]
fn run_with_diagnostics(
    request: &BeadComposeRequest,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    execute(
        request,
        BeadExecution {
            options: BeadExecutionOptions {
                render_by: BeadRenderBy::Bd,
                strict: false,
            },
            runner: Some(runner),
            diagnostics: Some(diagnostics),
            ..BeadExecution::default()
        },
    )
}

fn merge_bead_variables(request: &mut BeadComposeRequest) -> Result<(), BeadComposeError> {
    for (key, value) in &request.bead_variables {
        if request.compose_variables.contains_key(key) {
            return Err(BeadComposeError::BeadVariableKeyDuplicate { key: key.clone() });
        }
        request
            .compose_variables
            .insert(key.clone(), serde_json::Value::String(value.clone()));
    }
    request.bead_variables.clear();
    Ok(())
}

fn prepare_request(
    request: &mut BeadComposeRequest,
    options: &BeadExecutionOptions,
) -> Result<(), BeadComposeError> {
    let advanced = options.render_by == BeadRenderBy::ScCompose;
    validate_request_preamble(request, advanced)?;
    if advanced {
        merge_bead_variables(request)?;
    }
    Ok(())
}

/// `preview-attach`, `attach` and `repour`: render, then build the graph.
fn execute_graph(
    request: &BeadComposeRequest,
    options: &BeadExecutionOptions,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
    policy: Option<crate::revision::UncommittedPolicy>,
    compare_only: bool,
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let mut normalized = normalize_request(request)?;
    normalized.advanced = options.render_by == BeadRenderBy::ScCompose;
    let (formula_input, stages) =
        match render_stage(request, options, &normalized, crate::snapshot::output_error) {
            Ok(rendered) => rendered,
            Err(failed) => return Ok(*failed),
        };
    crate::graph::execute(
        request,
        runner,
        &normalized,
        &formula_input,
        bd_executable(request),
        (stages, policy, compare_only),
        diagnostics,
    )
}

/// `render`, `validate`, `preview-pour` and `pour`.
fn execute_formula(
    request: &BeadComposeRequest,
    options: &BeadExecutionOptions,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let mut normalized = normalize_request(request)?;
    normalized.advanced = options.render_by == BeadRenderBy::ScCompose;
    let (formula_input, mut stages) =
        match render_stage(request, options, &normalized, |_destination, error| error) {
            Ok(rendered) => rendered,
            Err(failed) => return Ok(*failed),
        };
    if request.operation == BeadOperation::Render {
        return Ok(receipt(
            request,
            normalized.rendered_formula,
            stages,
            BeadOutcome::Succeeded,
        ));
    }

    let bd = bd_executable(request);
    let cook_input = if request.operation.is_pour() {
        formula_input.path()
    } else {
        normalized.rendered_formula.as_path()
    };
    let cook = CommandSpec {
        executable: bd.clone(),
        args: cook_args(cook_input, request),
        working_directory: normalized.working_directory.clone(),
    };
    let cook_result = run_stage(runner, StageFailure::Cook, &cook, &mut stages)?;
    Presented {
        private: public_path_display(formula_input.path()),
        public: public_path_display(&normalized.rendered_formula),
    }
    .stages(&mut stages);
    if let Some(failed) = cook_result {
        return Ok(receipt(
            request,
            normalized.rendered_formula,
            stages,
            failed,
        ));
    }
    if request.operation == BeadOperation::Validate {
        return Ok(receipt(
            request,
            normalized.rendered_formula,
            stages,
            BeadOutcome::Succeeded,
        ));
    }

    crate::pour::execute_pour(
        request,
        runner,
        normalized,
        &formula_input,
        bd,
        stages,
        diagnostics,
    )
}

/// Render the formula into a private input and record the render stage.
///
/// `reserve_error` maps a failure to reserve the private input beside the
/// destination; attach reports it as an output-path error. A render failure
/// is returned as the finished failed receipt.
fn render_stage(
    request: &BeadComposeRequest,
    options: &BeadExecutionOptions,
    normalized: &NormalizedRequest,
    reserve_error: fn(&Path, BeadComposeError) -> BeadComposeError,
) -> Result<(InputSnapshot, Vec<BeadStageReceipt>), Box<BeadComposeReceipt>> {
    let render_started = Instant::now();
    let rendered = (|| {
        let rendered = render_formula_with_options(
            &normalized.template,
            &request.compose_variables,
            &normalized.working_directory,
            options.render_by == BeadRenderBy::ScCompose,
            options.strict,
            &normalized.allowed_roots,
        )?;
        let input = InputSnapshot::write(&normalized.rendered_formula, rendered.as_bytes())
            .map_err(|error| reserve_error(&normalized.rendered_formula, error))?;
        // Every operation writes the rendered formula exactly once and keeps
        // the private input until bd has read it. A pour destination outside
        // `working_directory` is permitted only in the active registry, which
        // `bd where` reveals later, so `crate::pour` publishes it after that
        // check.
        if !normalized.defers_publish(request.operation) {
            input.publish_copy(&normalized.rendered_formula)?;
        }
        Ok::<_, BeadComposeError>(input)
    })();
    match rendered {
        Ok(input) => Ok((
            input,
            vec![render_receipt(
                render_started,
                BeadStageOutcome::Succeeded,
                String::new(),
            )],
        )),
        Err(error) => Err(Box::new(receipt(
            request,
            normalized.rendered_formula.clone(),
            vec![render_receipt(
                render_started,
                BeadStageOutcome::Failed {
                    code: error.code().to_owned(),
                },
                excerpt(&error.to_string()),
            )],
            BeadOutcome::Failed {
                code: error.code().to_owned(),
            },
        ))),
    }
}

fn bd_executable(request: &BeadComposeRequest) -> PathBuf {
    request
        .bd_executable
        .clone()
        .unwrap_or_else(|| PathBuf::from("bd"))
}

impl NormalizedRequest {
    pub(crate) fn defers_publish(&self, operation: BeadOperation) -> bool {
        operation.is_pour() && !self.rendered_formula.starts_with(&self.working_directory)
    }
}

pub(crate) struct NormalizedRequest {
    pub(crate) working_directory: PathBuf,
    pub(crate) template: PathBuf,
    pub(crate) rendered_formula: PathBuf,
    pub(crate) allowed_roots: Vec<PathBuf>,
    pub(crate) advanced: bool,
}

fn normalize_request(request: &BeadComposeRequest) -> Result<NormalizedRequest, BeadComposeError> {
    let working_directory = fs::canonicalize(&request.working_directory).map_err(|_error| {
        BeadComposeError::TemplatePathInvalid {
            path: request.working_directory.clone(),
        }
    })?;
    let allowed_roots = canonical_allowed_roots(&working_directory, &request.allowed_roots)?;
    let template_roots = canonical_template_roots(&working_directory, &allowed_roots);
    let template_path = if request.template.is_absolute() {
        request.template.clone()
    } else {
        working_directory.join(&request.template)
    };
    let template = fs::canonicalize(template_path).map_err(|_error| {
        BeadComposeError::TemplatePathInvalid {
            path: request.template.clone(),
        }
    })?;
    validate_utf8_path(&working_directory)?;
    validate_utf8_path(&template)?;
    if !template.is_file() {
        return Err(BeadComposeError::FormulaPathNotFile {
            path: public_path_buf(&template),
        });
    }
    if !within_any(&template, &template_roots) {
        return Err(BeadComposeError::TemplateOutsideWorkingDirectory {
            path: public_path_buf(&template),
        });
    }
    let rendered_formula = normalize_output(&if request.rendered_formula.is_absolute() {
        request.rendered_formula.clone()
    } else {
        working_directory.join(&request.rendered_formula)
    })?;
    validate_utf8_path(&rendered_formula)?;
    if let Some(executable) = &request.bd_executable {
        validate_utf8_path(executable)?;
    }
    if !is_formula_path(&rendered_formula) {
        return Err(BeadComposeError::FormulaExtensionUnsupported {
            path: public_path_buf(&rendered_formula),
        });
    }
    if matches!(
        request.operation,
        BeadOperation::Render
            | BeadOperation::Validate
            | BeadOperation::PreviewAttach
            | BeadOperation::Attach
            | BeadOperation::Repour
            | BeadOperation::PreviewRepour
    ) && !within_any(&rendered_formula, std::slice::from_ref(&working_directory))
    {
        return Err(BeadComposeError::OutputOutsideWorkingDirectory {
            path: public_path_buf(&rendered_formula),
        });
    }
    validate_output_destination(&rendered_formula)?;
    if rendered_formula == template
        || fs::canonicalize(&rendered_formula).is_ok_and(|destination| destination == template)
    {
        return Err(BeadComposeError::OutputPathInvalid {
            path: public_path_buf(&rendered_formula),
            rule: "destination must differ from the input template".into(),
        });
    }
    Ok(NormalizedRequest {
        working_directory,
        template,
        rendered_formula,
        allowed_roots,
        advanced: false,
    })
}

fn within_any(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| path.starts_with(root))
}

fn canonical_allowed_roots(
    working_directory: &Path,
    allowed_roots: &[PathBuf],
) -> Result<Vec<PathBuf>, BeadComposeError> {
    allowed_roots
        .iter()
        .map(|root| {
            let path = working_directory.join(root);
            fs::canonicalize(&path)
                .and_then(|canonical| {
                    if canonical.is_dir() {
                        Ok(canonical)
                    } else {
                        Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidInput,
                            "not a directory",
                        ))
                    }
                })
                .map_err(|error| BeadComposeError::RequestDeserializationFailed {
                    message: format!(
                        "allowed_roots path `{}`: {error}",
                        public_path_display(&path)
                    ),
                })
        })
        .collect()
}

fn canonical_template_roots(working_directory: &Path, allowed_roots: &[PathBuf]) -> Vec<PathBuf> {
    std::iter::once(working_directory.to_path_buf())
        .chain(allowed_roots.iter().cloned())
        .collect()
}

fn validate_request_preamble(
    request: &BeadComposeRequest,
    advanced: bool,
) -> Result<(), BeadComposeError> {
    if request.schema != BEADS_SCHEMA_V1 {
        return Err(BeadComposeError::UnknownSchema {
            actual: request.schema.clone(),
        });
    }
    if (request.operation.is_pour() || request.operation.is_repour())
        && request.formula_name.is_none()
    {
        return Err(BeadComposeError::FormulaNameRequired);
    }
    if request.operation.writes_beads()
        && request.pour_authorization != Some(PourAuthorization::CreatePersistentBeads)
    {
        return Err(BeadComposeError::PourAuthorizationRequired);
    }
    validate_shape(request, advanced)?;
    let mut invalid_value = None;
    for (key, value) in &request.bead_variables {
        if !valid_bead_key(key) {
            return Err(BeadComposeError::BeadVariableKeyInvalid { key: key.clone() });
        }
        if !advanced && value.contains('\0') && invalid_value.is_none() {
            invalid_value = Some((key, value));
        }
    }
    if let Some((key, value)) = invalid_value {
        return Err(BeadComposeError::BeadVariableValueInvalid {
            key: key.clone(),
            value: value.clone(),
        });
    }

    Ok(())
}

fn validate_shape(request: &BeadComposeRequest, advanced: bool) -> Result<(), BeadComposeError> {
    let message = match request.operation {
        BeadOperation::PreviewAttach | BeadOperation::Attach => {
            if request.parent.is_none() {
                Some("attach requires parent")
            } else if request.ref_.is_none() {
                Some("attach requires ref")
            } else if !advanced && !request.bead_variables.is_empty() {
                Some("attach forbids bead_variables")
            } else {
                None
            }
        }
        BeadOperation::Repour | BeadOperation::PreviewRepour => {
            if request.parent.is_none() {
                Some("repour requires parent (the pour root, or the attach parent with ref)")
            } else if !advanced && !request.bead_variables.is_empty() {
                Some("repour forbids bead_variables")
            } else {
                None
            }
        }
        _ => return validate_formula_shape(request),
    };
    shape_result(message)
}

fn validate_formula_shape(request: &BeadComposeRequest) -> Result<(), BeadComposeError> {
    let shape_error = if request.parent.is_some() {
        Some("non-attach operations forbid parent")
    } else if request.ref_.is_some() {
        Some("non-attach operations forbid ref")
    } else if matches!(
        request.operation,
        BeadOperation::Render | BeadOperation::Validate
    ) && !request.relations.is_empty()
    {
        Some("render and validate forbid relations")
    } else {
        None
    };
    shape_result(shape_error)
}

fn shape_result(shape_error: Option<&str>) -> Result<(), BeadComposeError> {
    match shape_error {
        Some(message) => Err(BeadComposeError::RequestDeserializationFailed {
            message: message.to_owned(),
        }),
        None => Ok(()),
    }
}

fn validate_utf8_path(path: &Path) -> Result<(), BeadComposeError> {
    if path.to_str().is_some() {
        Ok(())
    } else {
        Err(BeadComposeError::PathNotUtf8 {
            path: public_path_buf(path),
        })
    }
}

fn normalize_output(path: &Path) -> Result<PathBuf, BeadComposeError> {
    let public_path = public_path_buf(path);
    let parent = path
        .parent()
        .ok_or_else(|| BeadComposeError::OutputPathInvalid {
            path: public_path.clone(),
            rule: String::from("an existing parent directory and file name are required"),
        })?;
    let parent = fs::canonicalize(parent).map_err(|error| {
        let rule = if error.kind() == std::io::ErrorKind::NotFound {
            let parent_display = public_path_display(parent);
            format!(
                "parent directory `{parent_display}` for `{}` must exist",
                public_path_display(path)
            )
        } else {
            String::from("parent directory must be resolvable")
        };
        BeadComposeError::OutputPathInvalid {
            path: public_path.clone(),
            rule,
        }
    })?;
    if !parent.is_dir() {
        return Err(BeadComposeError::OutputPathInvalid {
            path: public_path.clone(),
            rule: format!(
                "parent `{}` must be a directory",
                public_path_display(&parent)
            ),
        });
    }
    let name = path
        .file_name()
        .ok_or_else(|| BeadComposeError::OutputPathInvalid {
            path: public_path.clone(),
            rule: String::from("path must include a file name"),
        })?;
    Ok(parent.join(name))
}

fn valid_bead_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(character) if character.is_ascii_alphabetic() || character == '_')
        && chars
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

fn is_formula_path(path: &Path) -> bool {
    let value = path.to_string_lossy();
    value.ends_with(".formula.toml") || value.ends_with(".formula.json")
}

fn cook_args(rendered_formula: &Path, request: &BeadComposeRequest) -> Vec<String> {
    let mut args = vec![
        String::from("cook"),
        public_path_display(rendered_formula),
        String::from("--dry-run"),
        String::from("--json"),
    ];
    append_variables(&mut args, request);
    args
}

pub(crate) fn append_variables(args: &mut Vec<String>, request: &BeadComposeRequest) {
    for (key, value) in &request.bead_variables {
        args.push(String::from("--var"));
        args.push(format!("{key}={value}"));
    }
}

/// Closed mapping for process stages that return status-bearing failures.
#[derive(Clone, Copy)]
pub(crate) enum StageFailure {
    Cook,
    ResolveActiveRegistry,
    PreviewPour,
    Pour,
}

impl StageFailure {
    fn stage(self) -> BeadStage {
        match self {
            Self::Cook => BeadStage::Validate,
            Self::ResolveActiveRegistry => BeadStage::ResolveActiveRegistry,
            Self::PreviewPour => BeadStage::PreviewPour,
            Self::Pour => BeadStage::Pour,
        }
    }

    fn error(self, exit_status: Option<i32>, diagnostic: &str) -> BeadComposeError {
        match self {
            Self::Cook => BeadComposeError::CookFailed {
                exit_status,
                cause: short_cause(diagnostic),
            },
            Self::ResolveActiveRegistry => {
                BeadComposeError::ActiveRegistryResolutionFailed { exit_status }
            }
            Self::PreviewPour => BeadComposeError::PreviewPourFailed { exit_status },
            Self::Pour => BeadComposeError::PourFailed { exit_status },
        }
    }
}

pub(crate) fn run_stage(
    runner: &dyn ProcessRunner,
    failure: StageFailure,
    spec: &CommandSpec,
    stages: &mut Vec<BeadStageReceipt>,
) -> Result<Option<BeadOutcome>, BeadComposeError> {
    match run_stage_with_output(runner, failure, spec, stages)? {
        Ok(_) => Ok(None),
        Err(outcome) => Ok(Some(outcome)),
    }
}

pub(crate) fn run_stage_with_output(
    runner: &dyn ProcessRunner,
    failure: StageFailure,
    spec: &CommandSpec,
    stages: &mut Vec<BeadStageReceipt>,
) -> Result<Result<ProcessOutput, BeadOutcome>, BeadComposeError> {
    let stage = failure.stage();
    let output = runner.run(spec).map_err(|error| {
        crate::error::spawn_error(stage, spec.executable.clone(), &error, str::to_owned)
    })?;
    if output.exit_status == Some(0) {
        stages.push(process_receipt(
            stage,
            spec,
            &output,
            BeadStageOutcome::Succeeded,
        ));
        Ok(Ok(output))
    } else {
        let diagnostic = crate::error::process_output_diagnostic(&output);
        let code = failure
            .error(output.exit_status, diagnostic)
            .code()
            .to_owned();
        stages.push(process_receipt(
            stage,
            spec,
            &output,
            BeadStageOutcome::Failed { code: code.clone() },
        ));
        Ok(Err(BeadOutcome::Failed { code }))
    }
}

pub(crate) fn receipt(
    request: &BeadComposeRequest,
    rendered_formula: PathBuf,
    stages: Vec<BeadStageReceipt>,
    outcome: BeadOutcome,
) -> BeadComposeReceipt {
    let public_rendered_formula = public_path_display(&rendered_formula);
    let private_rendered_formula = rendered_formula
        .into_os_string()
        .to_string_lossy()
        .into_owned();
    let presented = Presented {
        private: private_rendered_formula,
        public: public_rendered_formula,
    };
    let mut stages = stages;
    presented.stages(&mut stages);
    BeadComposeReceipt {
        schema: BEADS_SCHEMA_V1.to_owned(),
        operation: request.operation,
        rendered_formula: PathBuf::from(presented.public),
        stages,
        outcome,
        pour_mode: None,
        graph: None,
        missing_edges: Vec::new(),
    }
}

fn render_receipt(
    started: Instant,
    outcome: BeadStageOutcome,
    stderr_excerpt: String,
) -> BeadStageReceipt {
    let mut receipt = BeadStageReceipt::no_process(BeadStage::Render, stderr_excerpt, outcome);
    receipt.elapsed_ms = elapsed_ms(started.elapsed());
    receipt
}

pub(crate) fn process_receipt(
    stage: BeadStage,
    spec: &CommandSpec,
    output: &ProcessOutput,
    outcome: BeadStageOutcome,
) -> BeadStageReceipt {
    BeadStageReceipt {
        stage,
        argv: spec.argv(),
        exit_status: output.exit_status,
        elapsed_ms: elapsed_ms(output.elapsed),
        stdout_excerpt: excerpt(&output.stdout),
        stderr_excerpt: excerpt(&output.stderr),
        outcome,
    }
}

fn mark_last_stage_failed(stages: &mut [BeadStageReceipt], code: String) {
    if let Some(receipt) = stages.last_mut() {
        receipt.outcome = BeadStageOutcome::Failed { code };
    }
}

pub(crate) fn failed_last_stage_receipt(
    request: &BeadComposeRequest,
    rendered_formula: PathBuf,
    mut stages: Vec<BeadStageReceipt>,
    error: &BeadComposeError,
) -> BeadComposeReceipt {
    let code = error.code().to_owned();
    mark_last_stage_failed(&mut stages, code.clone());
    receipt(
        request,
        rendered_formula,
        stages,
        BeadOutcome::Failed { code },
    )
}

fn elapsed_ms(duration: std::time::Duration) -> u64 {
    duration.as_millis().try_into().unwrap_or(u64::MAX)
}

pub(crate) fn excerpt(value: &str) -> String {
    value.chars().take(OUTPUT_EXCERPT_LIMIT).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeMap, VecDeque};
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use serde_json::{Map, json};

    use super::BEADS_SCHEMA_V1;
    #[cfg(unix)]
    use crate::StdProcessRunner;
    use crate::paths::public_path_display;
    use crate::{
        BeadComposeError, BeadComposeRequest, BeadOperation, BeadOutcome, CommandSpec,
        ProcessOutput, ProcessRunner,
    };

    pub(crate) fn run_request(
        request: &BeadComposeRequest,
        runner: &dyn ProcessRunner,
    ) -> Result<crate::BeadComposeReceipt, BeadComposeError> {
        super::execute(
            request,
            crate::BeadExecution {
                options: crate::BeadExecutionOptions {
                    render_by: crate::BeadRenderBy::Bd,
                    strict: false,
                },
                runner: Some(runner),
                ..crate::BeadExecution::default()
            },
        )
    }

    static WORKSPACE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn unsupported_revision_operations_use_request_shape_errors() {
        for operation in [
            BeadOperation::Render,
            BeadOperation::Validate,
            BeadOperation::PreviewAttach,
            BeadOperation::Attach,
        ] {
            let directory = tempfile::tempdir().unwrap();
            let request = request(directory.path(), operation);
            let runner = FakeRunner::default();
            let error = super::execute(
                &request,
                crate::BeadExecution {
                    revision: Some(crate::GraphRevisionOptions::new(
                        crate::ExistingGraphTarget::PourRoot(crate::BeadId::new("proj-1").unwrap()),
                        crate::UncommittedPolicy::Refuse,
                    )),
                    runner: Some(&runner),
                    ..crate::BeadExecution::default()
                },
            )
            .unwrap_err();
            assert_eq!(error.code(), "BEADS_REQUEST_DESERIALIZATION_FAILED");
            assert!(
                matches!(&error, BeadComposeError::RequestDeserializationFailed { message }
                if message == "graph revision requires pour, preview_pour, repour, or preview_repour")
            );
            assert_eq!(
                error.to_string(),
                "invalid Beads composition request: graph revision requires pour, preview_pour, repour, or preview_repour"
            );
            assert!(runner.calls.lock().unwrap().is_empty());
            assert!(!request.rendered_formula.exists());
        }
    }

    #[test]
    fn execution_defaults_render_without_bd_and_do_not_infer_a_revision() {
        let directory = tempfile::tempdir().unwrap();
        let mut request = request(directory.path(), BeadOperation::Render);
        request.bead_variables.clear();
        fs::write(&request.template, "result = 42\n").unwrap();
        let receipt = super::execute(&request, crate::BeadExecution::default()).unwrap();
        assert_eq!(receipt.outcome, BeadOutcome::Succeeded);
        assert_eq!(
            fs::read_to_string(&request.rendered_formula).unwrap(),
            "result = 42"
        );
        request.operation = BeadOperation::PreviewPour;
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        let runner = FakeRunner::default();
        let error = super::execute(
            &request,
            crate::BeadExecution {
                runner: Some(&runner),
                ..crate::BeadExecution::default()
            },
        )
        .unwrap_err();
        assert!(
            matches!(error, BeadComposeError::RequestDeserializationFailed { message } if message == "non-attach operations forbid parent")
        );
        assert!(runner.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn explicit_revision_forwards_typed_diagnostics_and_restores_operation() {
        for operation in [
            BeadOperation::PreviewPour,
            BeadOperation::Pour,
            BeadOperation::PreviewRepour,
            BeadOperation::Repour,
        ] {
            let directory = tempfile::tempdir().unwrap();
            let mut request = request(directory.path(), operation);
            request.bead_variables.clear();
            request.pour_authorization = Some(crate::PourAuthorization::CreatePersistentBeads);
            fs::write(&request.template, "formula = \"example\"\n").unwrap();
            let revision = crate::GraphRevisionOptions::new(
                crate::ExistingGraphTarget::Attach {
                    parent: crate::BeadId::new("nosuch").unwrap(),
                    reference: crate::GraphRef::new("chain").unwrap(),
                },
                crate::UncommittedPolicy::Refuse,
            );
            let runner = FakeRunner::with_outputs([
                success(
                    r#"{"formula":"example","type":"workflow","steps":[{"id":"a","title":"A"}]}"#,
                ),
                success("[]"),
            ]);
            let mut diagnostics = Vec::new();
            let receipt = super::execute(&request, crate::BeadExecution {
                revision: Some(revision), runner: Some(&runner),
                diagnostics: Some(&mut |error| {
                    assert!(matches!(error, BeadComposeError::GraphParentNotFound { parent } if parent.as_str() == "nosuch"));
                    diagnostics.push(serde_json::to_value(error).unwrap());
                }), ..crate::BeadExecution::default()
            }).unwrap();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0]["details"], json!({"parent":"nosuch"}));
            assert_eq!(receipt.operation, operation);
            assert_eq!(
                receipt.outcome,
                BeadOutcome::Refused {
                    code: "BEADS_GRAPH_PARENT_NOT_FOUND".into()
                }
            );
            assert_eq!(runner.calls.lock().unwrap().len(), 2);
            assert!(request.parent.is_none());
            assert!(request.ref_.is_none());
        }
    }

    #[test]
    fn revision_route_rejects_invalid_bead_variable_before_merging() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::PreviewPour);
        request.bead_variables = BTreeMap::from([(String::from("1bad"), String::from("x"))]);
        let revision = crate::revision::GraphRevisionOptions::new(
            crate::revision::ExistingGraphTarget::PourRoot(crate::BeadId::new("proj-1").unwrap()),
            crate::revision::UncommittedPolicy::Refuse,
        );
        let execution = crate::BeadExecutionOptions {
            render_by: crate::BeadRenderBy::ScCompose,
            strict: false,
        };
        let error = super::execute(
            &request,
            crate::BeadExecution {
                revision: Some(revision.clone()),
                options: execution.clone(),
                runner: Some(&FakeRunner::default()),
                ..crate::BeadExecution::default()
            },
        )
        .expect_err("invalid key must be checked on revision route");
        assert!(
            matches!(error, BeadComposeError::BeadVariableKeyInvalid { ref key } if key == "1bad"),
            "{error}"
        );
        fs::remove_dir_all(root).expect("cleanup workspace");
    }

    #[cfg(windows)]
    #[test]
    fn cook_arguments_use_the_same_public_path_as_receipts() {
        let root = workspace();
        let request = request(&root, BeadOperation::Validate);
        let path = Path::new(r"\\?\C:\Users\test\example.formula.toml");
        let args = super::cook_args(path, &request);
        assert_eq!(args[1], public_path_display(path));
        assert_eq!(args[1], r"C:\Users\test\example.formula.toml");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[derive(Default)]
    pub(crate) struct FakeRunner {
        outputs: Mutex<VecDeque<ProcessOutput>>,
        pub(crate) calls: Mutex<Vec<CommandSpec>>,
    }

    impl FakeRunner {
        pub(crate) fn with_outputs(outputs: impl IntoIterator<Item = ProcessOutput>) -> Self {
            Self {
                outputs: Mutex::new(outputs.into_iter().collect()),
                calls: Mutex::default(),
            }
        }
    }

    impl ProcessRunner for FakeRunner {
        fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
            self.calls.lock().expect("calls lock").push(spec.clone());
            self.outputs
                .lock()
                .expect("outputs lock")
                .pop_front()
                .ok_or_else(|| io::Error::other("missing fake process output"))
        }
    }

    struct UnavailableRunner;

    impl ProcessRunner for UnavailableRunner {
        fn run(&self, _spec: &CommandSpec) -> io::Result<ProcessOutput> {
            Err(io::Error::new(io::ErrorKind::NotFound, "bd not found"))
        }
    }

    struct InvalidInputRunner;

    impl ProcessRunner for InvalidInputRunner {
        fn run(&self, _spec: &CommandSpec) -> io::Result<ProcessOutput> {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "argument cannot be represented",
            ))
        }
    }

    struct OutputLimitRunner;

    impl ProcessRunner for OutputLimitRunner {
        fn run(&self, _spec: &CommandSpec) -> io::Result<ProcessOutput> {
            Err(crate::runner::process_output_limit_error())
        }
    }

    pub(crate) fn success(stdout: &str) -> ProcessOutput {
        ProcessOutput {
            exit_status: Some(0),
            stdout: stdout.to_owned(),
            stderr: String::new(),
            elapsed: Duration::from_millis(2),
        }
    }

    fn failure() -> ProcessOutput {
        ProcessOutput {
            exit_status: Some(7),
            stdout: String::new(),
            stderr: String::from("invalid formula"),
            elapsed: Duration::from_millis(2),
        }
    }

    pub(crate) fn where_output(active_beads_dir: &Path) -> ProcessOutput {
        success(&serde_json::json!({ "path": active_beads_dir }).to_string())
    }

    pub(crate) fn workspace() -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let sequence = WORKSPACE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sc-composer-beads-test-{}-{unique}-{sequence}",
            std::process::id(),
        ));
        fs::create_dir_all(&root).expect("create test workspace");
        root
    }

    pub(crate) fn request(root: &Path, operation: BeadOperation) -> BeadComposeRequest {
        let template = root.join("example.formula.toml.j2");
        fs::write(
            &template,
            "{% for person in people %}- {{{ person.name }}}\\n{% endfor %}runtime = \"{{ bead_var }}\"\\n",
        )
        .expect("write template");
        BeadComposeRequest {
            schema: String::from(BEADS_SCHEMA_V1),
            operation,
            working_directory: root.into(),
            allowed_roots: Vec::new(),
            template,
            rendered_formula: root.join("example.formula.toml"),
            compose_variables: Map::from_iter([(String::from("people"), json!([{"name": "Ada"}]))]),
            formula_name: Some(crate::FormulaName::new("example").expect("formula name")),
            bead_variables: BTreeMap::from([
                (String::from("zebra"), String::from("last")),
                (String::from("alpha"), String::from("first")),
            ]),
            bd_executable: Some(PathBuf::from("fake-bd")),
            pour_authorization: None,
            parent: None,
            ref_: None,
            relations: Vec::new(),
        }
    }

    #[test]
    fn registry_relations_emit_typed_diagnostic_and_preserve_refusal_receipt() {
        for operation in [BeadOperation::PreviewPour, BeadOperation::Pour] {
            let directory = tempfile::tempdir().expect("workspace");
            let root = fs::canonicalize(directory.path()).unwrap();
            let mut request = request(&root, operation);
            request.pour_authorization = Some(crate::PourAuthorization::CreatePersistentBeads);
            request.rendered_formula = root.join(".beads/formulas/example.formula.toml");
            fs::create_dir_all(request.rendered_formula.parent().unwrap()).unwrap();
            fs::write(&request.template, r#"formula = "example""#).unwrap();
            request.relations = serde_json::from_value(json!([
                {"from":"step:build","to":"bead:proj-2","type":"related"}
            ]))
            .unwrap();
            let runner =
                FakeRunner::with_outputs([success("{}"), where_output(&root.join(".beads"))]);
            let mut diagnostics = Vec::new();
            let receipt = super::run_with_diagnostics(&request, &runner, &mut |error| {
                assert!(matches!(
                    error,
                    BeadComposeError::GraphRelationInvalid {
                        index: 0,
                        reason: crate::GraphRelationInvalidReason::RegistryPour,
                    }
                ));
                diagnostics.push(serde_json::to_value(error).unwrap());
            })
            .unwrap();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0]["code"], "BEADS_GRAPH_RELATION_INVALID");
            assert_eq!(
                diagnostics[0]["details"],
                json!({"index":0,"reason":"registry_pour"})
            );
            assert_eq!(
                receipt.outcome,
                BeadOutcome::Refused {
                    code: "BEADS_GRAPH_RELATION_INVALID".into()
                }
            );
            assert_eq!(receipt.pour_mode, Some(crate::BeadPourMode::Registry));
            let stage = receipt.stages.last().unwrap();
            assert_eq!(
                stage.stage,
                if operation == BeadOperation::PreviewPour {
                    crate::BeadStage::PreviewPour
                } else {
                    crate::BeadStage::Pour
                }
            );
            assert_eq!(
                stage.outcome,
                crate::BeadStageOutcome::Failed {
                    code: "BEADS_GRAPH_RELATION_INVALID".into()
                }
            );
            assert!(stage.argv.is_empty());
            assert_eq!(stage.exit_status, None);
            assert_eq!(
                stage.stderr_excerpt,
                "invalid graph relation 0: registry_pour; correct the relation"
            );
            let calls = runner.calls.lock().unwrap();
            assert_eq!(calls.len(), 2);
            assert_eq!(calls[0].args[0], "cook");
            assert_eq!(calls[1].args, ["where", "--json"]);
        }
    }

    #[test]
    fn graph_cook_failure_diagnostic_names_public_source_not_private_snapshot() {
        struct FailingCook;
        impl ProcessRunner for FailingCook {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                assert_eq!(spec.args[0], "cook");
                assert!(spec.args[1].contains(".sc-compose-input-"));
                let mut output = success("");
                output.exit_status = Some(3);
                output.stderr = format!("cannot cook {}\n", spec.args[1]);
                Ok(output)
            }
        }
        let root = fs::canonicalize(workspace()).unwrap();
        let mut request = request(&root, BeadOperation::PreviewAttach);
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
        request.bead_variables.clear();
        fs::write(&request.template, "formula = \"example\"\n").unwrap();
        let mut diagnostics = Vec::new();
        let receipt = super::run_with_diagnostics(&request, &FailingCook, &mut |error| {
            assert!(!error.to_string().contains(".sc-compose-input-"));
            diagnostics.push(serde_json::to_value(error).unwrap());
        })
        .unwrap();
        let public = public_path_display(&request.rendered_formula);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0]["code"], "BEADS_COOK_FAILED");
        assert!(
            diagnostics[0]["message"]
                .as_str()
                .unwrap()
                .contains(&public)
        );
        let wire = serde_json::to_string(&(receipt, diagnostics)).unwrap();
        assert!(!wire.contains(".sc-compose-input-"), "{wire}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn graph_create_diagnostic_names_public_plan_before_truncation() {
        struct FailingCreate(FakeRunner);
        impl ProcessRunner for FailingCreate {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                if spec.args[0] == "create" {
                    assert!(spec.args[2].contains(".sc-compose-input-"));
                    assert!(Path::new(&spec.args[2]).is_file());
                    let mut output = success("{}");
                    output.exit_status = Some(7);
                    output.stderr = format!("cannot apply {} ", spec.args[2]).repeat(100);
                    return Ok(output);
                }
                self.0.run(spec)
            }
        }
        for operation in [BeadOperation::PreviewAttach, BeadOperation::Attach] {
            let root = fs::canonicalize(workspace()).unwrap();
            let mut request = request(&root, operation);
            request.parent = Some(crate::BeadId::new("proj-1").unwrap());
            request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
            request.pour_authorization = Some(crate::PourAuthorization::CreatePersistentBeads);
            request.bead_variables.clear();
            fs::write(&request.template, "formula = \"example\"\n").unwrap();
            let runner = FailingCreate(FakeRunner::with_outputs([
                success(
                    r#"{"formula":"example","type":"workflow","steps":[{"id":"a","title":"A"}]}"#,
                ),
                success(r#"[{"id":"proj-1"}]"#),
            ]));
            let mut diagnostics = Vec::new();
            let receipt = super::run_with_diagnostics(&request, &runner, &mut |error| {
                assert!(matches!(error, BeadComposeError::GraphApplyFailed { .. }));
                assert!(!error.to_string().contains(".sc-compose-input-"));
                diagnostics.push(serde_json::to_value(error).unwrap());
            })
            .unwrap();
            let public = public_path_display(&PathBuf::from(format!(
                "{}.graph.json",
                request.rendered_formula.display()
            )));
            assert_eq!(diagnostics.len(), 1);
            let error = &diagnostics[0];
            assert_eq!(error["details"]["command"][3], public);
            assert!(
                error["details"]["cause"]
                    .as_str()
                    .unwrap()
                    .contains(&public)
            );
            assert!(error["message"].as_str().unwrap().contains(&public));
            let wire = serde_json::to_string(&(receipt, diagnostics)).unwrap();
            assert!(!wire.contains(".sc-compose-input-"), "{wire}");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn exit_zero_apply_with_unusable_response_retains_unconfirmed_diagnostic() {
        let root = fs::canonicalize(workspace()).unwrap();
        let mut request = request(&root, BeadOperation::Attach);
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
        request.pour_authorization = Some(crate::PourAuthorization::CreatePersistentBeads);
        request.bead_variables.clear();
        fs::write(&request.template, "formula = \"example\"\n").unwrap();
        let runner = FakeRunner::with_outputs([
            success(r#"{"formula":"example","type":"workflow","steps":[{"id":"a","title":"A"}]}"#),
            success(r#"[{"id":"proj-1"}]"#),
            success("not-json"),
        ]);
        let mut diagnostics = Vec::new();
        let receipt = super::run_with_diagnostics(&request, &runner, &mut |error| {
            diagnostics.push(serde_json::to_value(error).unwrap());
        })
        .unwrap();
        assert_eq!(
            receipt.outcome,
            BeadOutcome::Failed {
                code: "BEADS_GRAPH_APPLY_UNCONFIRMED".into()
            }
        );
        assert_eq!(diagnostics.len(), 1);
        let error = &diagnostics[0];
        assert_eq!(error["code"], "BEADS_GRAPH_APPLY_UNCONFIRMED");
        assert_eq!(error["details"]["ids"], json!(["proj-1", "proj-1.chain-a"]));
        assert!(
            error["recovery"]
                .as_str()
                .unwrap()
                .contains("Reconcile before pouring again")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn attach_output_refusal_retains_exact_path_in_typed_diagnostic() {
        for operation in [BeadOperation::PreviewAttach, BeadOperation::Attach] {
            let root = fs::canonicalize(workspace()).unwrap();
            let mut request = request(&root, operation);
            request.parent = Some(crate::BeadId::new("proj-1").unwrap());
            request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
            request.pour_authorization = Some(crate::PourAuthorization::CreatePersistentBeads);
            request.bead_variables.clear();
            fs::write(&request.template, "formula = \"example\"\n").unwrap();
            let mut path = request.rendered_formula.as_os_str().to_os_string();
            path.push(".graph.json");
            let path = PathBuf::from(path);
            fs::create_dir(&path).unwrap();
            let public = crate::paths::public_path_buf(&path);
            let runner = FakeRunner::with_outputs([
                success(
                    r#"{"formula":"example","type":"workflow","steps":[{"id":"a","title":"A"}]}"#,
                ),
                success(r#"[{"id":"proj-1"}]"#),
            ]);
            let mut diagnostics = Vec::new();
            let receipt = super::run_with_diagnostics(&request, &runner, &mut |error| {
                assert!(matches!(error, BeadComposeError::GraphPlanPathInvalid { path: actual, .. } if actual == &public));
                diagnostics.push(serde_json::to_value(error).unwrap());
            }).unwrap();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(
                diagnostics[0]["details"]["value"],
                public.to_string_lossy().as_ref()
            );
            assert_eq!(
                receipt.outcome,
                BeadOutcome::Refused {
                    code: "BEADS_OUTPUT_PATH_INVALID".into()
                }
            );
            assert!(receipt.graph.is_none());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn graph_diagnostic_callback_retains_typed_error_without_changing_receipt_json() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::PreviewAttach);
        request.parent = Some(crate::BeadId::new("nosuch").unwrap());
        request.ref_ = Some(crate::GraphRef::new("r").unwrap());
        request.bead_variables.clear();
        fs::write(&request.template, "formula = \"example\"\n").unwrap();
        let runner = FakeRunner::with_outputs([
            success(r#"{"formula":"example","type":"workflow","steps":[{"id":"a","title":"A"}]}"#),
            success("[]"),
        ]);
        let mut diagnostics = Vec::new();
        let receipt = super::run_with_diagnostics(&request, &runner, &mut |error| {
            assert!(matches!(error, BeadComposeError::GraphParentNotFound { parent } if parent.as_str() == "nosuch"));
            diagnostics.push(serde_json::to_value(error).unwrap());
        }).unwrap();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0]["details"], json!({"parent":"nosuch"}));
        assert_eq!(
            diagnostics[0]["recovery"],
            "Create the parent or name an existing bead."
        );
        let wire = serde_json::to_value(&receipt).unwrap();
        assert_eq!(
            wire["outcome"],
            json!({"refused":{"code":"BEADS_GRAPH_PARENT_NOT_FOUND"}})
        );
        assert!(wire.get("error").is_none());
        assert!(wire.get("diagnostics").is_none());
        assert!(
            receipt
                .stages
                .last()
                .unwrap()
                .stderr_excerpt
                .contains("graph parent `nosuch` does not exist")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn render_keeps_beads_runtime_placeholders_and_renders_structured_values() {
        let root = workspace();
        let result = run_request(
            &request(&root, BeadOperation::Render),
            &FakeRunner::default(),
        )
        .expect("render result");
        assert_eq!(result.outcome, BeadOutcome::Succeeded);
        let rendered =
            fs::read_to_string(root.join("example.formula.toml")).expect("rendered formula");
        assert!(rendered.contains("- Ada"));
        assert!(rendered.contains("{{ bead_var }}"));
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn validate_uses_direct_sorted_bd_arguments() {
        let root = workspace();
        let runner = FakeRunner::with_outputs([success("{}")]);
        let result = run_request(&request(&root, BeadOperation::Validate), &runner)
            .expect("validate result");
        assert_eq!(result.outcome, BeadOutcome::Succeeded);
        let calls = runner.calls.lock().expect("calls lock");
        assert_eq!(calls.len(), 1);
        let canonical_output = fs::canonicalize(&root)
            .expect("canonical root")
            .join("example.formula.toml");
        assert_eq!(
            calls[0].args,
            vec![
                "cook",
                public_path_display(&canonical_output).as_str(),
                "--dry-run",
                "--json",
                "--var",
                "alpha=first",
                "--var",
                "zebra=last",
            ]
        );
        drop(calls);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn failed_validation_blocks_later_stages_and_records_receipt() {
        let root = workspace();
        let runner = FakeRunner::with_outputs([failure()]);
        let result = run_request(&request(&root, BeadOperation::PreviewPour), &runner)
            .expect("failed receipt");
        assert_eq!(
            result.outcome,
            BeadOutcome::Failed {
                code: String::from("BEADS_COOK_FAILED")
            }
        );
        assert_eq!(result.stages.len(), 2);
        assert_eq!(runner.calls.lock().expect("calls lock").len(), 1);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn unavailable_bd_returns_a_stable_error_before_a_process_receipt() {
        let root = workspace();
        let error = run_request(&request(&root, BeadOperation::Validate), &UnavailableRunner)
            .expect_err("missing executable must fail");
        assert_eq!(error.code(), "BEADS_BD_UNAVAILABLE");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn invalid_process_arguments_are_not_misattributed_as_bd_unavailable() {
        let root = workspace();
        let error = run_request(
            &request(&root, BeadOperation::Validate),
            &InvalidInputRunner,
        )
        .expect_err("invalid process arguments must fail distinctly");
        assert!(matches!(
            error,
            BeadComposeError::ProcessArgumentInvalid { ref executable, ref message }
                if executable == Path::new("fake-bd")
                    && message == "argument cannot be represented"
        ));
        assert_eq!(error.code(), "BEADS_PROCESS_ARGUMENT_INVALID");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn bounded_process_output_failure_is_typed_and_names_the_stage() {
        let root = workspace();
        let error = run_request(&request(&root, BeadOperation::Validate), &OutputLimitRunner)
            .expect_err("output limit must be a typed failure");
        assert!(matches!(
            error,
            BeadComposeError::ProcessOutputLimitExceeded {
                stage: crate::BeadStage::Validate,
                limit_bytes: crate::runner::PROCESS_OUTPUT_LIMIT_BYTES,
            }
        ));
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn registry_process_failures_preserve_stage_codes_status_and_evidence() {
        for (operation, stage, code, successful_stages) in [
            (
                BeadOperation::Validate,
                crate::BeadStage::Validate,
                "BEADS_COOK_FAILED",
                0,
            ),
            (
                BeadOperation::PreviewPour,
                crate::BeadStage::ResolveActiveRegistry,
                "BEADS_WHERE_FAILED",
                1,
            ),
            (
                BeadOperation::PreviewPour,
                crate::BeadStage::PreviewPour,
                "BEADS_PREVIEW_POUR_FAILED",
                2,
            ),
            (
                BeadOperation::Pour,
                crate::BeadStage::Pour,
                "BEADS_POUR_FAILED",
                2,
            ),
        ] {
            for status in [Some(7), None] {
                let root = workspace();
                let beads_dir = root.join(".beads");
                let registry = beads_dir.join("formulas");
                fs::create_dir_all(&registry).expect("registry");
                let mut request = request(&root, operation);
                request.rendered_formula = registry.join("example.formula.toml");
                request.pour_authorization = Some(crate::PourAuthorization::CreatePersistentBeads);
                let mut outputs = Vec::new();
                if successful_stages > 0 {
                    outputs.push(success("{}"));
                }
                if successful_stages > 1 {
                    outputs.push(where_output(&beads_dir));
                }
                let mut failed_output = failure();
                failed_output.exit_status = status;
                failed_output.stdout = "partial output".into();
                outputs.push(failed_output);
                let runner = FakeRunner::with_outputs(outputs);

                let receipt = run_request(&request, &runner).expect("receipt");
                assert_eq!(receipt.outcome, BeadOutcome::Failed { code: code.into() });
                assert_eq!(receipt.stages.len(), successful_stages + 2);
                let failed_stage = receipt.stages.last().expect("failed stage");
                assert_eq!(failed_stage.stage, stage);
                assert_eq!(
                    failed_stage.outcome,
                    crate::BeadStageOutcome::Failed { code: code.into() }
                );
                assert_eq!(failed_stage.exit_status, status);
                assert_eq!(failed_stage.stdout_excerpt, "partial output");
                assert_eq!(failed_stage.stderr_excerpt, "invalid formula");
                assert_eq!(failed_stage.elapsed_ms, 2);
                let calls = runner.calls.lock().expect("calls");
                assert_eq!(calls.len(), successful_stages + 1);
                assert_eq!(
                    failed_stage.argv,
                    calls.last().expect("attempted command").argv()
                );
                drop(calls);
                fs::remove_dir_all(root).expect("cleanup");
            }
        }
    }

    #[test]
    fn persistent_pour_without_authorization_spawns_nothing() {
        let root = workspace();
        let runner = FakeRunner::default();
        let error = run_request(&request(&root, BeadOperation::Pour), &runner)
            .expect_err("authorization must be rejected");
        assert_eq!(error.code(), "BEADS_POUR_AUTH_REQUIRED");
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn request_preconditions_reject_without_spawning_bd() {
        let root = workspace();
        let assert_rejected = |request: &BeadComposeRequest, expected_code: &str| {
            let runner = FakeRunner::default();
            let error =
                run_request(request, &runner).expect_err("request precondition must be rejected");
            assert_eq!(error.code(), expected_code);
            assert!(runner.calls.lock().expect("calls lock").is_empty());
        };

        let mut unknown_schema = request(&root, BeadOperation::PreviewPour);
        unknown_schema.schema = String::from("unsupported/v1");
        assert_rejected(&unknown_schema, "BEADS_UNKNOWN_SCHEMA");

        let mut missing_name = request(&root, BeadOperation::PreviewPour);
        missing_name.formula_name = None;
        assert_rejected(&missing_name, "BEADS_FORMULA_NAME_REQUIRED");

        let mut malformed_key = request(&root, BeadOperation::PreviewPour);
        malformed_key
            .bead_variables
            .insert(String::from("?bad"), String::from("value"));
        assert_rejected(&malformed_key, "BEADS_VARIABLE_KEY_INVALID");

        let mut unsupported_extension = request(&root, BeadOperation::PreviewPour);
        unsupported_extension.rendered_formula = root.join("example.invalid");
        assert_rejected(
            &unsupported_extension,
            "BEADS_FORMULA_EXTENSION_UNSUPPORTED",
        );

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn relative_allowed_roots_use_request_working_directory() {
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path().join("work");
        let shared = temp.path().join("shared");
        fs::create_dir(&work).unwrap();
        fs::create_dir(&shared).unwrap();
        let mut request = request(&work, BeadOperation::Render);
        request.template = PathBuf::from("../shared/example.formula.toml.j2");
        fs::write(work.join(&request.template), "name = \"example\"").unwrap();
        for root in [PathBuf::from("../shared"), shared.clone()] {
            request.allowed_roots = vec![root];
            let runner = FakeRunner::default();
            let receipt = run_request(&request, &runner).expect("allowed external template");
            assert_eq!(receipt.outcome, BeadOutcome::Succeeded);
            assert!(runner.calls.lock().unwrap().is_empty());
            assert!(request.rendered_formula.is_file());
        }
    }

    #[test]
    fn invalid_allowed_roots_are_request_errors_before_rendering() {
        let temp = tempfile::tempdir().unwrap();
        let mut request = request(temp.path(), BeadOperation::Render);
        let not_directory = temp.path().join("root-file");
        fs::write(&not_directory, "file").unwrap();
        for root in [PathBuf::from("missing-root"), not_directory] {
            request.allowed_roots = vec![root.clone()];
            let runner = FakeRunner::default();
            let error = run_request(&request, &runner).expect_err("bad root must be refused");
            assert!(
                matches!(&error, BeadComposeError::RequestDeserializationFailed { message }
                if message.contains("allowed_roots") && message.contains(&root.to_string_lossy().to_string()))
            );
            assert_eq!(error.code(), "BEADS_REQUEST_DESERIALIZATION_FAILED");
            assert!(runner.calls.lock().unwrap().is_empty());
            assert!(!request.rendered_formula.exists());
        }
    }

    #[test]
    fn template_outside_working_directory_is_rejected() {
        let root = workspace();
        let outside = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.template = outside.join("outside.formula.toml.j2");
        fs::write(&request.template, "name = \"{{{ name }}}\"").expect("write outside template");
        let error =
            run_request(&request, &FakeRunner::default()).expect_err("template escape must fail");
        assert!(matches!(
            error,
            BeadComposeError::TemplateOutsideWorkingDirectory { .. }
        ));
        fs::remove_dir_all(root).expect("cleanup root");
        fs::remove_dir_all(outside).expect("cleanup outside");
    }

    #[cfg(unix)]
    #[test]
    fn final_output_symlink_is_rejected_without_touching_its_target() {
        use std::os::unix::fs::symlink;

        let root = workspace();
        let outside = workspace();
        let target = outside.join("outside.formula.toml");
        fs::write(&target, "keep this content").expect("write target");
        let request = request(&root, BeadOperation::Render);
        symlink(&target, &request.rendered_formula).expect("create output symlink");

        let runner = FakeRunner::default();
        let error =
            run_request(&request, &runner).expect_err("final output symlink must be rejected");

        assert!(matches!(error, BeadComposeError::OutputPathSymlink { .. }));
        assert_eq!(
            fs::read_to_string(&target).expect("read target"),
            "keep this content"
        );
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup root");
        fs::remove_dir_all(outside).expect("cleanup outside");
    }

    #[cfg(windows)]
    #[test]
    fn final_output_symlink_is_rejected_without_touching_its_target() {
        use std::os::windows::fs::symlink_file;

        let root = workspace();
        let outside = workspace();
        let target = outside.join("outside.formula.toml");
        fs::write(&target, "keep this content").expect("write target");
        let request = request(&root, BeadOperation::Render);
        if let Err(error) = symlink_file(&target, &request.rendered_formula) {
            eprintln!(
                "skipping Windows symlink assertion because the test account lacks symlink permission: {error}"
            );
            fs::remove_dir_all(root).expect("cleanup root");
            fs::remove_dir_all(outside).expect("cleanup outside");
            return;
        }

        let runner = FakeRunner::default();
        let error =
            run_request(&request, &runner).expect_err("final output symlink must be rejected");

        assert!(matches!(error, BeadComposeError::OutputPathSymlink { .. }));
        assert_eq!(
            fs::read_to_string(&target).expect("read target"),
            "keep this content"
        );
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup root");
        fs::remove_dir_all(outside).expect("cleanup outside");
    }

    #[test]
    fn invalid_bead_key_precedes_earlier_invalid_value() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Validate);
        request.bead_variables = BTreeMap::from([
            ("a".to_owned(), "bad\0value".to_owned()),
            ("z!bad".to_owned(), "ok".to_owned()),
        ]);
        let error = super::validate_request_preamble(&request, false).unwrap_err();
        assert!(
            matches!(error, BeadComposeError::BeadVariableKeyInvalid { ref key } if key == "z!bad")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shape_validation_keeps_required_fields_before_legacy_variable_restriction() {
        let root = workspace();
        for operation in [
            BeadOperation::Attach,
            BeadOperation::PreviewAttach,
            BeadOperation::Repour,
            BeadOperation::PreviewRepour,
        ] {
            let mut request = request(&root, operation);
            let attach = matches!(
                operation,
                BeadOperation::Attach | BeadOperation::PreviewAttach
            );
            let parent_message = if attach {
                "attach requires parent"
            } else {
                "repour requires parent (the pour root, or the attach parent with ref)"
            };
            for advanced in [false, true] {
                let error = super::validate_shape(&request, advanced).unwrap_err();
                assert!(
                    matches!(error, BeadComposeError::RequestDeserializationFailed { ref message } if message == parent_message)
                );
            }
            request.parent = Some(crate::BeadId::new("proj-1").unwrap());
            if attach {
                for advanced in [false, true] {
                    let error = super::validate_shape(&request, advanced).unwrap_err();
                    assert!(
                        matches!(error, BeadComposeError::RequestDeserializationFailed { ref message } if message == "attach requires ref")
                    );
                }
                request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
            }
            let legacy_message = if attach {
                "attach forbids bead_variables"
            } else {
                "repour forbids bead_variables"
            };
            let error = super::validate_shape(&request, false).unwrap_err();
            assert!(
                matches!(error, BeadComposeError::RequestDeserializationFailed { ref message } if message == legacy_message)
            );
            super::validate_shape(&request, true).expect("advanced shape accepts bead variables");
        }
        fs::remove_dir_all(root).unwrap();
    }

    // FUZZ-4177-ENC-01 (adversarial fuzz campaign 20260817-2, path-encoding-probe):
    // regression coverage for rejecting an argv-illegal value before process
    // launch and reporting the offending variable rather than bd unavailability.
    #[cfg(unix)]
    #[test]
    fn nul_byte_poisoned_bead_variable_value_is_rejected_as_invalid() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Validate);
        request.bd_executable = Some(PathBuf::from("/bin/echo"));
        request
            .bead_variables
            .insert(String::from("payload"), String::from("legit\u{0}withnul"));

        let error = run_request(&request, &StdProcessRunner)
            .expect_err("a NUL-poisoned bead variable value must be rejected");

        assert!(matches!(
            error,
            BeadComposeError::BeadVariableValueInvalid { ref key, ref value }
                if key == "payload" && value == "legit\u{0}withnul"
        ));
        assert_eq!(error.code(), "BEADS_VARIABLE_VALUE_INVALID");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn direct_rust_non_utf8_path_is_rejected_before_rendering() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula =
            root.join(OsString::from_vec(b"output-\xff.formula.toml".to_vec()));

        let runner = FakeRunner::default();
        let error = run_request(&request, &runner)
            .expect_err("non-UTF-8 direct Rust path must be rejected");

        assert!(matches!(error, BeadComposeError::PathNotUtf8 { .. }));
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup");
    }
    #[test]
    fn fuzz_012_relative_rendered_formula_is_under_working_directory() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula = PathBuf::from("nested/output.formula.toml");
        fs::create_dir_all(root.join("nested")).expect("output directory");
        let receipt = run_request(&request, &FakeRunner::default()).expect("render receipt");
        assert!(
            receipt
                .rendered_formula
                .ends_with("nested/output.formula.toml")
        );
        assert!(receipt.rendered_formula.is_file());
        fs::remove_dir_all(root).expect("cleanup");
    }
}

#[cfg(test)]
mod fuzz_055_tests {
    use super::*;

    #[test]
    fn fuzz_055_snapshot_paths_are_not_exposed_in_stage_evidence() {
        let snapshot = Path::new("/work/.sc-compose-input-1.formula.toml");
        let source = Path::new("/work/rendered.formula.toml");
        let snapshot_display = public_path_display(snapshot);
        let mut stages = vec![BeadStageReceipt {
            stage: BeadStage::Validate,
            argv: vec!["cook".into(), snapshot_display.clone()],
            exit_status: Some(7),
            elapsed_ms: 0,
            stdout_excerpt: snapshot_display.clone(),
            stderr_excerpt: format!("failed {snapshot_display}"),
            outcome: BeadStageOutcome::Failed {
                code: "BEADS_COOK_FAILED".into(),
            },
        }];
        Presented {
            private: public_path_display(snapshot),
            public: public_path_display(source),
        }
        .stages(&mut stages);
        let evidence = format!("{:?}", stages[0]);
        assert!(evidence.contains("rendered.formula.toml"));
        assert!(!evidence.contains(".sc-compose-input-"));
    }
}

/// t40-f1: every user-visible error path derived from `fs::canonicalize` must
/// pass through `public_path_display` so Windows never shows `\\?\` paths.
///
/// On non-Windows hosts canonical paths have no verbatim prefix, so the tests
/// install `PUBLIC_PATH_MARKER`, which `public_path_display` prepends. A site
/// that bypasses `public_path_display` therefore lacks the marker and fails.
#[cfg(all(test, not(windows)))]
mod public_path_error_tests {
    use std::fs;

    use super::execute;
    use super::tests::{FakeRunner, request, workspace};
    use crate::paths::PUBLIC_PATH_MARKER;
    use crate::{BeadComposeError, BeadOperation};

    const MARKER: &str = "PUBLIC-PATH<>";

    struct MarkerGuard;

    impl MarkerGuard {
        fn install() -> Self {
            PUBLIC_PATH_MARKER.with(|marker| *marker.borrow_mut() = Some(MARKER.to_owned()));
            Self
        }
    }

    impl Drop for MarkerGuard {
        fn drop(&mut self) {
            PUBLIC_PATH_MARKER.with(|marker| *marker.borrow_mut() = None);
        }
    }

    fn assert_public(error: &BeadComposeError, code: &str) {
        assert_eq!(error.code(), code);
        let display = error.to_string();
        let json = serde_json::to_string(error).expect("error JSON");
        for text in [&display, &json] {
            assert!(
                text.contains(MARKER),
                "path bypassed public_path_display: {text}"
            );
            assert!(!text.contains(r"\\?\"), "verbatim prefix leaked: {text}");
        }
    }

    fn run(request: &crate::BeadComposeRequest) -> BeadComposeError {
        execute(
            request,
            crate::BeadExecution {
                runner: Some(&FakeRunner::default()),
                ..crate::BeadExecution::default()
            },
        )
        .expect_err("request must be rejected")
    }

    #[test]
    fn formula_path_not_file_uses_public_path() {
        let _guard = MarkerGuard::install();
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.template = root.join("directory.formula.toml.j2");
        fs::create_dir(&request.template).expect("template directory");
        assert_public(&run(&request), "BEADS_FORMULA_NOT_FILE");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn template_outside_working_directory_uses_public_path() {
        let _guard = MarkerGuard::install();
        let root = workspace();
        let other = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.template = other.join("outside.formula.toml.j2");
        fs::write(&request.template, "x = 1\n").expect("outside template");
        assert_public(&run(&request), "BEADS_TEMPLATE_OUTSIDE_WORKING_DIR");
        fs::remove_dir_all(root).expect("cleanup");
        fs::remove_dir_all(other).expect("cleanup");
    }

    #[test]
    fn formula_extension_unsupported_uses_public_path() {
        let _guard = MarkerGuard::install();
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula = root.join("example.invalid");
        assert_public(&run(&request), "BEADS_FORMULA_EXTENSION_UNSUPPORTED");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn output_outside_working_directory_uses_public_path() {
        let _guard = MarkerGuard::install();
        let root = workspace();
        let other = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula = other.join("outside.formula.toml");
        assert_public(&run(&request), "BEADS_OUTPUT_OUTSIDE_WORKING_DIR");
        fs::remove_dir_all(root).expect("cleanup");
        fs::remove_dir_all(other).expect("cleanup");
    }

    #[test]
    fn output_destination_directory_uses_public_path() {
        let _guard = MarkerGuard::install();
        let root = workspace();
        let request = request(&root, BeadOperation::Render);
        fs::create_dir(&request.rendered_formula).expect("destination directory");
        assert_public(&run(&request), "BEADS_OUTPUT_PATH_INVALID");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn output_destination_symlink_uses_public_path() {
        let _guard = MarkerGuard::install();
        let root = workspace();
        let request = request(&root, BeadOperation::Render);
        std::os::unix::fs::symlink(&request.template, &request.rendered_formula)
            .expect("destination symlink");
        assert_public(&run(&request), "BEADS_OUTPUT_PATH_SYMLINK");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn non_utf8_path_uses_public_path() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let _guard = MarkerGuard::install();
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula =
            root.join(OsString::from_vec(b"output-\xff.formula.toml".to_vec()));
        assert_public(&run(&request), "BEADS_PATH_NOT_UTF8");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn snapshot_output_error_uses_public_path() {
        let _guard = MarkerGuard::install();
        let error = crate::snapshot::output_error(
            std::path::Path::new("/work/rendered.formula.toml"),
            BeadComposeError::RenderFailed {
                message: String::from("boom"),
            },
        );
        assert_public(&error, "BEADS_OUTPUT_PATH_INVALID");
    }
}
