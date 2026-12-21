//! Render-to-`bd` operation staging.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::codes;
use crate::contract::{
    BEADS_SCHEMA_V1, BeadComposeReceipt, BeadComposeRequest, BeadExecutionOptions, BeadOperation,
    BeadOutcome, BeadRenderBy, BeadStage, BeadStageOutcome, BeadStageReceipt, PourAuthorization,
};
use crate::error::{
    BeadComposeError, error_code, output_path_invalid, template_path_invalid,
    variable_value_invalid,
};
use crate::paths::{present_snapshot_paths, public_path_buf, public_path_display};
use crate::render::{render_formula_with_options, validate_output_destination};
use crate::runner::{CommandSpec, ProcessOutput, ProcessRunner, excerpt};
use crate::snapshot::InputSnapshot;

/// Inputs shared by Beads adapters when executing a request.
pub struct ExecuteInput<'a> {
    /// The typed request to execute.
    pub request: &'a BeadComposeRequest,
    /// Rendering and validation options.
    pub options: &'a BeadExecutionOptions,
    /// Optional explicit existing graph root.
    pub root: Option<crate::BeadId>,
    /// Permit revising an uncommitted graph.
    pub allow_uncommitted: bool,
    /// Additional host-provided read roots.
    pub host_roots: &'a [PathBuf],
    /// Host default Beads executable when none is specified in the request.
    pub bd: Option<&'a Path>,
    /// Process execution boundary.
    pub runner: &'a dyn ProcessRunner,
}

impl std::fmt::Debug for ExecuteInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecuteInput")
            .field("request", self.request)
            .field("options", self.options)
            .field("root", &self.root)
            .field("allow_uncommitted", &self.allow_uncommitted)
            .field("host_roots", &self.host_roots)
            .field("bd", &self.bd)
            .finish_non_exhaustive()
    }
}

impl<'a> ExecuteInput<'a> {
    /// Create an execution input with no host overrides.
    #[must_use]
    pub fn new(
        request: &'a BeadComposeRequest,
        options: &'a BeadExecutionOptions,
        runner: &'a dyn ProcessRunner,
    ) -> Self {
        Self {
            request,
            options,
            root: None,
            allow_uncommitted: false,
            host_roots: &[],
            bd: None,
            runner,
        }
    }
}

/// Receipt and diagnostics from a completed execution.
#[derive(Debug)]
pub struct ExecuteOutcome {
    /// Native receipt.
    pub receipt: BeadComposeReceipt,
    /// Diagnostics retained from execution.
    pub diagnostics: Vec<crate::BeadDiagnostic>,
    /// Canonical refusal details, if present.
    pub refusal: Option<crate::BeadDiagnostic>,
}

/// Execute a request with the same routing and host defaults across adapters.
///
/// # Errors
/// Returns the native error when execution fails before a receipt is produced.
pub fn execute(input: ExecuteInput<'_>) -> Result<ExecuteOutcome, BeadComposeError> {
    let mut request = input.request.clone();
    request.allowed_roots.extend_from_slice(input.host_roots);
    if request.bd_executable.is_none() {
        request.bd_executable = input.bd.map(Path::to_path_buf);
    }
    let revision =
        crate::revision_options_for_request(&mut request, input.root, input.allow_uncommitted);
    let mut diagnostics = Vec::new();
    let mut refusal = None;
    let mut record = |error: &BeadComposeError| {
        if let Some(details) = crate::BeadDiagnostic::refused(error) {
            refusal = Some(details);
        }
        diagnostics.push(crate::BeadDiagnostic::from_error(error));
    };
    let receipt = if let Some(revision) = revision {
        execute_graph_revision_with_diagnostics(
            &request,
            &revision,
            input.options,
            input.runner,
            &mut record,
        )?
    } else {
        execute_with_options_runner_and_diagnostics(
            &request,
            input.options,
            input.runner,
            &mut record,
        )?
    };
    Ok(ExecuteOutcome {
        receipt,
        diagnostics,
        refusal,
    })
}

fn merge_bead_variables(request: &mut BeadComposeRequest) -> Result<(), BeadComposeError> {
    for (key, value) in &request.bead_variables {
        if request.compose_variables.contains_key(key) {
            return Err(codes::beads_variable_key_duplicate(key));
        }
        request
            .compose_variables
            .insert(key.clone(), serde_json::Value::String(value.clone()));
    }
    request.bead_variables.clear();
    Ok(())
}

fn prepare_sc_compose_request(request: &mut BeadComposeRequest) -> Result<(), BeadComposeError> {
    validate_request_preamble(request, BeadRenderBy::ScCompose, false)
        .map_err(|error| crate::error::with_default_stage(error, BeadStage::Request))?;
    merge_bead_variables(request)
        .map_err(|error| crate::error::with_default_stage(error, BeadStage::Request))
}

pub(crate) fn execute_graph_revision_with_diagnostics(
    request: &BeadComposeRequest,
    options: &crate::revision::GraphRevisionOptions,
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
        return Err(codes::beads_pour_auth_required());
    }
    let original_operation = request.operation;
    let compare_only = matches!(
        original_operation,
        BeadOperation::Pour | BeadOperation::PreviewPour
    );
    if compare_only {
        request.operation = BeadOperation::PreviewRepour;
    }
    if !request.operation.is_repour() {
        return Err(codes::beads_request_deserialization_failed(
            crate::error::messages::GRAPH_REVISION_OPERATION,
        ));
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
    if execution.render_by == BeadRenderBy::ScCompose {
        prepare_sc_compose_request(&mut request)?;
    }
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

#[cfg(test)]
fn execute_with_runner_and_diagnostics(
    request: &BeadComposeRequest,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    execute_with_options_runner_and_diagnostics(
        request,
        &BeadExecutionOptions {
            render_by: BeadRenderBy::Bd,
            strict: false,
        },
        runner,
        diagnostics,
    )
}

pub(crate) fn execute_with_options_runner_and_diagnostics(
    request: &BeadComposeRequest,
    options: &BeadExecutionOptions,
    runner: &dyn ProcessRunner,
    diagnostics: &mut dyn FnMut(&BeadComposeError),
) -> Result<BeadComposeReceipt, BeadComposeError> {
    let mut effective = request.clone();
    if options.render_by == BeadRenderBy::ScCompose {
        prepare_sc_compose_request(&mut effective)?;
    }
    let request = &effective;
    if crate::graph::is_attach(request.operation) || request.operation.is_repour() {
        execute_graph(request, options, runner, diagnostics, None, false)
    } else {
        execute_formula(request, options, runner, diagnostics)
    }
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
    let prepared = match prepare(request, options, crate::snapshot::output_error, true) {
        Ok(prepared) => prepared,
        Err(PrepareFailure::Native(error)) => return Err(error),
        Err(PrepareFailure::Receipt(failed)) => return Ok(*failed),
    };
    let Prepared {
        request: effective_request,
        normalized,
        formula_input,
        stages,
    } = prepared;
    let request = &effective_request;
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
    let prepared = match prepare(
        request,
        options,
        |_destination, error| error,
        is_pour(request.operation),
    ) {
        Ok(prepared) => prepared,
        Err(PrepareFailure::Native(error)) => return Err(error),
        Err(PrepareFailure::Receipt(failed)) => return Ok(*failed),
    };
    let Prepared {
        request: effective_request,
        normalized,
        formula_input,
        mut stages,
    } = prepared;
    let request = &effective_request;
    if request.operation == BeadOperation::Render {
        return Ok(
            ReceiptDraft::new(request, normalized.rendered_formula, stages)
                .finish(BeadOutcome::Succeeded),
        );
    }

    let bd = bd_executable(request);
    let cook_input = if is_pour(request.operation) {
        formula_input.path()
    } else {
        normalized.rendered_formula.as_path()
    };
    let cook = CommandSpec {
        executable: bd.clone(),
        args: cook_args(cook_input, request),
        working_directory: normalized.working_directory.clone(),
    };
    let cook_result =
        run_stage_with_output(runner, codes::BEADS_COOK_FAILED, &cook, &mut stages)?.err();
    present_snapshot_paths(
        &mut stages,
        formula_input.path(),
        &normalized.rendered_formula,
    );
    if let Some(failed) = cook_result {
        return Ok(ReceiptDraft::new(request, normalized.rendered_formula, stages).finish(failed));
    }
    if request.operation == BeadOperation::Validate {
        return Ok(
            ReceiptDraft::new(request, normalized.rendered_formula, stages)
                .finish(BeadOutcome::Succeeded),
        );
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

struct Prepared {
    request: BeadComposeRequest,
    normalized: NormalizedRequest,
    formula_input: InputSnapshot,
    stages: Vec<BeadStageReceipt>,
}

enum PrepareFailure {
    Native(BeadComposeError),
    Receipt(Box<BeadComposeReceipt>),
}

fn prepare(
    request: &BeadComposeRequest,
    options: &BeadExecutionOptions,
    reserve_error: fn(&Path, BeadComposeError) -> BeadComposeError,
    apply_relations: bool,
) -> Result<Prepared, PrepareFailure> {
    let mut normalized = validate_request(request, options.render_by).map_err(|error| {
        PrepareFailure::Native(crate::error::with_default_stage(error, BeadStage::Request))
    })?;
    normalized.advanced = options.render_by == BeadRenderBy::ScCompose;
    let mut request = request.clone();
    if apply_relations {
        crate::relation_rules::apply(&mut request, &normalized).map_err(PrepareFailure::Native)?;
    }
    let (formula_input, stages) = render_stage(&request, options, &normalized, reserve_error)
        .map_err(PrepareFailure::Receipt)?;
    Ok(Prepared {
        request,
        normalized,
        formula_input,
        stages,
    })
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
        let input = InputSnapshot::reserve(&normalized.rendered_formula)
            .map_err(|error| reserve_error(&normalized.rendered_formula, error))?;
        render_formula_with_options(
            &normalized.template,
            input.path(),
            &request.compose_variables,
            &normalized.working_directory,
            &normalized.allowed_roots,
            options.render_by == BeadRenderBy::ScCompose,
            options.strict,
        )?;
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
        Err(error) => Err(Box::new(
            ReceiptDraft::new(
                request,
                normalized.rendered_formula.clone(),
                vec![render_receipt(
                    render_started,
                    BeadStageOutcome::Failed {
                        code: error_code(&error).to_owned(),
                    },
                    excerpt(&crate::error::error_chain(&error)),
                )],
            )
            .finish(BeadOutcome::Failed {
                code: error_code(&error).to_owned(),
            }),
        )),
    }
}

fn bd_executable(request: &BeadComposeRequest) -> PathBuf {
    request
        .bd_executable
        .clone()
        .unwrap_or_else(|| PathBuf::from(crate::runner::DEFAULT_BD))
}

fn is_pour(operation: BeadOperation) -> bool {
    matches!(operation, BeadOperation::PreviewPour | BeadOperation::Pour)
}

impl NormalizedRequest {
    pub(crate) fn defers_publish(&self, operation: BeadOperation) -> bool {
        is_pour(operation) && !self.rendered_formula.starts_with(&self.working_directory)
    }
}

pub(crate) struct NormalizedRequest {
    pub(crate) working_directory: PathBuf,
    pub(crate) allowed_roots: Vec<PathBuf>,
    pub(crate) template: PathBuf,
    pub(crate) rendered_formula: PathBuf,
    pub(crate) advanced: bool,
}

fn normalize_allowed_roots(
    roots: &[PathBuf],
    working_directory: &Path,
) -> Result<Vec<PathBuf>, BeadComposeError> {
    roots
        .iter()
        .map(|root| {
            let path = working_directory.join(root);
            let canonical = fs::canonicalize(&path)
                .map_err(|error| template_path_invalid(&public_path_buf(&path), Some(error)))?;
            if !canonical.is_dir() {
                return Err(template_path_invalid(&public_path_buf(&path), None));
            }
            Ok(canonical)
        })
        .collect()
}

fn normalize_template(
    request: &BeadComposeRequest,
    working_directory: &Path,
    allowed_roots: &[PathBuf],
) -> Result<PathBuf, BeadComposeError> {
    let template_path = if request.template.is_absolute() {
        request.template.clone()
    } else {
        working_directory.join(&request.template)
    };
    let template = fs::canonicalize(template_path)
        .map_err(|error| template_path_invalid(&request.template, Some(error)))?;
    validate_utf8_path(working_directory)?;
    validate_utf8_path(&template)?;
    if !template.is_file() {
        return Err(codes::beads_formula_not_file(
            public_path_buf(&template).display(),
        ));
    }
    if !template.starts_with(working_directory)
        && !allowed_roots.iter().any(|root| template.starts_with(root))
    {
        return Err(codes::beads_template_outside_working_dir(
            public_path_buf(&template).display(),
        ));
    }
    Ok(template)
}

fn validate_request(
    request: &BeadComposeRequest,
    render_by: BeadRenderBy,
) -> Result<NormalizedRequest, BeadComposeError> {
    validate_request_preamble(request, render_by, true)?;
    let working_directory = fs::canonicalize(&request.working_directory)
        .map_err(|error| template_path_invalid(&request.working_directory, Some(error)))?;
    let allowed_roots = normalize_allowed_roots(&request.allowed_roots, &working_directory)?;
    let template = normalize_template(request, &working_directory, &allowed_roots)?;
    let rendered_formula = normalize_output(&if request.rendered_formula.is_absolute() {
        request.rendered_formula.clone()
    } else {
        working_directory.join(&request.rendered_formula)
    })?;
    validate_utf8_path(&rendered_formula)?;
    if let Some(executable) = &request.bd_executable {
        validate_utf8_path(executable)?;
    }
    if crate::formula::output_suffix(&rendered_formula).is_none() {
        return Err(codes::beads_formula_extension_unsupported(
            public_path_buf(&rendered_formula).display(),
        ));
    }
    if !is_pour(request.operation) && !rendered_formula.starts_with(&working_directory) {
        return Err(codes::beads_output_outside_working_dir(
            public_path_buf(&rendered_formula).display(),
        ));
    }
    validate_output_destination(&rendered_formula)?;
    if rendered_formula == template
        || fs::canonicalize(&rendered_formula).is_ok_and(|destination| destination == template)
    {
        return Err(output_path_invalid(
            &public_path_buf(&rendered_formula),
            "destination must differ from the input template",
        ));
    }
    Ok(NormalizedRequest {
        working_directory,
        allowed_roots,
        template,
        rendered_formula,
        advanced: false,
    })
}

fn validate_request_preamble(
    request: &BeadComposeRequest,
    render_by: BeadRenderBy,
    values_passed_to_bd: bool,
) -> Result<(), BeadComposeError> {
    if request.schema != BEADS_SCHEMA_V1 {
        return Err(codes::beads_unknown_schema(&request.schema));
    }
    if matches!(
        request.operation,
        BeadOperation::PreviewPour
            | BeadOperation::Pour
            | BeadOperation::Repour
            | BeadOperation::PreviewRepour
    ) && request.formula_name.is_none()
    {
        return Err(codes::beads_formula_name_required());
    }
    if matches!(
        request.operation,
        BeadOperation::Pour | BeadOperation::Attach | BeadOperation::Repour
    ) && request.pour_authorization != Some(PourAuthorization::CreatePersistentBeads)
    {
        return Err(codes::beads_pour_auth_required());
    }
    validate_shape(request, render_by)?;
    for key in request.bead_variables.keys() {
        if !valid_bead_key(key) {
            return Err(codes::beads_variable_key_invalid(key));
        }
    }
    if values_passed_to_bd {
        for (key, value) in &request.bead_variables {
            if value.contains('\0') {
                return Err(variable_value_invalid(key, value));
            }
        }
    }
    Ok(())
}

fn validate_shape(
    request: &BeadComposeRequest,
    render_by: BeadRenderBy,
) -> Result<(), BeadComposeError> {
    let message = if crate::graph::is_attach(request.operation) {
        if request.parent.is_none() {
            Some(crate::error::messages::ATTACH_PARENT_REQUIRED)
        } else if request.ref_.is_none() {
            Some(crate::error::messages::ATTACH_REF_REQUIRED)
        } else if render_by == BeadRenderBy::Bd && !request.bead_variables.is_empty() {
            Some(crate::error::messages::ATTACH_VARIABLES_FORBIDDEN)
        } else {
            None
        }
    } else if request.operation.is_repour() {
        if request.parent.is_none() {
            Some(crate::error::messages::REPOUR_PARENT_REQUIRED)
        } else if render_by == BeadRenderBy::Bd && !request.bead_variables.is_empty() {
            Some(crate::error::messages::REPOUR_VARIABLES_FORBIDDEN)
        } else {
            None
        }
    } else if request.parent.is_some() {
        Some(crate::error::messages::NON_ATTACH_PARENT_FORBIDDEN)
    } else if request.ref_.is_some() {
        Some(crate::error::messages::NON_ATTACH_REF_FORBIDDEN)
    } else if matches!(
        request.operation,
        BeadOperation::Render | BeadOperation::Validate
    ) && !request.relations.is_empty()
    {
        Some(crate::error::messages::RENDER_RELATIONS_FORBIDDEN)
    } else {
        None
    };
    if let Some(message) = message {
        return Err(codes::beads_request_deserialization_failed(message));
    }
    Ok(())
}

fn validate_utf8_path(path: &Path) -> Result<(), BeadComposeError> {
    if path.to_str().is_some() {
        Ok(())
    } else {
        Err(codes::beads_path_not_utf8(public_path_buf(path).display()))
    }
}

fn normalize_output(path: &Path) -> Result<PathBuf, BeadComposeError> {
    let public_path = public_path_buf(path);
    let parent = path.parent().ok_or_else(|| {
        output_path_invalid(
            &public_path,
            crate::error::messages::OUTPUT_PARENT_AND_NAME_REQUIRED,
        )
    })?;
    let parent = fs::canonicalize(parent).map_err(|error| {
        let rule = if error.kind() == std::io::ErrorKind::NotFound {
            let parent_display = if parent.as_os_str().is_empty() {
                path.display().to_string()
            } else {
                public_path_display(parent)
            };
            sc_error::fill(
                crate::error::messages::OUTPUT_PARENT_MISSING,
                &[&parent_display, &public_path_display(path)],
            )
        } else {
            crate::error::messages::OUTPUT_PARENT_UNRESOLVABLE.to_owned()
        };
        output_path_invalid(&public_path, rule)
    })?;
    if !parent.is_dir() {
        return Err(output_path_invalid(
            &public_path,
            sc_error::fill(
                crate::error::messages::OUTPUT_PARENT_NOT_DIRECTORY,
                &[&public_path_display(&parent)],
            ),
        ));
    }
    let name = path.file_name().ok_or_else(|| {
        output_path_invalid(&public_path, crate::error::messages::OUTPUT_NAME_REQUIRED)
    })?;
    Ok(parent.join(name))
}

fn valid_bead_key(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(character) if character.is_ascii_alphabetic() || character == '_')
        && chars
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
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

pub(crate) fn run_stage_with_output(
    runner: &dyn ProcessRunner,
    code: sc_error::Code,
    spec: &CommandSpec,
    stages: &mut Vec<BeadStageReceipt>,
) -> Result<Result<ProcessOutput, BeadOutcome>, BeadComposeError> {
    let stage = crate::error::row_stage(code).unwrap_or(BeadStage::Validate);
    let output = runner.run(spec).map_err(|error| {
        crate::runner::classify_process_error(error, stage, &spec.executable, None)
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
        let code = code.wire().to_owned();
        stages.push(process_receipt(
            stage,
            spec,
            &output,
            BeadStageOutcome::Failed { code: code.clone() },
        ));
        Ok(Err(BeadOutcome::Failed { code }))
    }
}

pub(crate) struct ReceiptDraft<'a> {
    request: &'a BeadComposeRequest,
    rendered_formula: PathBuf,
    stages: Vec<BeadStageReceipt>,
    pour_mode: Option<crate::BeadPourMode>,
}

impl<'a> ReceiptDraft<'a> {
    pub(crate) fn new(
        request: &'a BeadComposeRequest,
        rendered_formula: PathBuf,
        stages: Vec<BeadStageReceipt>,
    ) -> Self {
        Self {
            request,
            rendered_formula,
            stages,
            pour_mode: None,
        }
    }

    pub(crate) fn finish(self, outcome: BeadOutcome) -> BeadComposeReceipt {
        let public_rendered_formula = public_path_display(&self.rendered_formula);
        let private_rendered_formula = self
            .rendered_formula
            .as_os_str()
            .to_string_lossy()
            .into_owned();
        let mut stages = self.stages;
        crate::paths::rewrite_stage_paths(
            &mut stages,
            &private_rendered_formula,
            &public_rendered_formula,
        );
        BeadComposeReceipt {
            schema: BEADS_SCHEMA_V1.to_owned(),
            operation: self.request.operation,
            rendered_formula: PathBuf::from(public_rendered_formula),
            stages,
            outcome,
            pour_mode: self.pour_mode,
            graph: None,
            missing_edges: Vec::new(),
        }
    }

    pub(crate) fn fail_last(mut self, error: &BeadComposeError) -> BeadComposeReceipt {
        let code = error_code(error).to_owned();
        if let Some(stage) = self.stages.last_mut() {
            stage.outcome = BeadStageOutcome::Failed { code: code.clone() };
        }
        self.finish(BeadOutcome::Failed { code })
    }

    pub(crate) fn pour_mode(mut self, mode: crate::BeadPourMode) -> Self {
        self.pour_mode = Some(mode);
        self
    }
}

fn render_receipt(
    started: Instant,
    outcome: BeadStageOutcome,
    stderr_excerpt: String,
) -> BeadStageReceipt {
    let mut receipt = BeadStageReceipt::no_process(BeadStage::Render, outcome, stderr_excerpt);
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

fn elapsed_ms(duration: std::time::Duration) -> u64 {
    duration.as_millis().try_into().unwrap_or(u64::MAX)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeMap, VecDeque};
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;

    use serde_json::{Map, json};

    use super::BEADS_SCHEMA_V1;
    #[cfg(unix)]
    use crate::StdProcessRunner;
    use crate::fs_fixture::{TempRoot, temp_root};
    use crate::paths::public_path_display;
    use crate::{
        BeadComposeRequest, BeadOperation, BeadOutcome, CommandSpec, ProcessOutput, ProcessRunner,
    };

    pub(crate) fn bd_options() -> crate::BeadExecutionOptions {
        crate::BeadExecutionOptions {
            render_by: crate::BeadRenderBy::Bd,
            strict: false,
        }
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

    #[test]
    fn request_allowed_roots_widen_reads_but_not_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let peer = dir.path().join("peer");
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&peer).unwrap();
        fs::write(peer.join("shared.j2"), "peer content").unwrap();
        let mut request = request(&work, BeadOperation::Render);
        fs::write(&request.template, "@<../peer/shared.j2>").unwrap();
        request.allowed_roots = vec!["../peer".into()];
        let runner = FakeRunner::default();
        let result = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .unwrap();
        assert_eq!(result.outcome, BeadOutcome::Succeeded);
        assert!(
            fs::read_to_string(&request.rendered_formula)
                .unwrap()
                .contains("peer content")
        );
        let canonical_work = fs::canonicalize(&work).unwrap();
        request.allowed_roots = vec!["../missing".into()];
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &runner,
        ))
        .expect_err("a missing allowed root is invalid");
        assert_eq!(error.code(), crate::codes::BEADS_TEMPLATE_PATH_INVALID);
        assert_eq!(
            error.message(),
            crate::codes::beads_template_path_invalid(
                crate::paths::public_path_buf(&canonical_work.join("../missing")).display()
            )
            .message()
        );
        fs::write(dir.path().join("not-a-directory"), "file").unwrap();
        request.allowed_roots = vec!["../not-a-directory".into()];
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &runner,
        ))
        .expect_err("a file cannot be an allowed root");
        assert_eq!(error.code(), crate::codes::BEADS_TEMPLATE_PATH_INVALID);
        assert_eq!(
            error.message(),
            crate::codes::beads_template_path_invalid(
                crate::paths::public_path_buf(&canonical_work.join("../not-a-directory")).display()
            )
            .message()
        );
        request.allowed_roots = vec!["../peer".into()];
        request.rendered_formula = peer.join("outside.formula.toml");
        let outside = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .unwrap_err();
        assert_eq!(
            outside.code(),
            crate::codes::BEADS_OUTPUT_OUTSIDE_WORKING_DIR
        );
    }

    pub(crate) fn workspace() -> TempRoot {
        temp_root("sc-composer-beads-execute")
    }

    #[test]
    fn missing_output_parent_preserves_placeholder_text_in_parent_name() {
        let root = workspace();
        let parent = root.join("parent-{1}");
        let output = parent.join("rendered.formula.toml");

        let error = super::normalize_output(&output).expect_err("missing parent must be rejected");
        assert_eq!(error.code(), crate::codes::BEADS_OUTPUT_PATH_INVALID);
        let rule = error
            .detail::<crate::error::PathRule>()
            .expect("output path rule")
            .rule
            .clone();
        assert_eq!(
            rule,
            format!(
                "parent directory `{}` for `{}` must exist",
                public_path_display(&parent),
                public_path_display(&output)
            )
        );
    }

    pub(crate) fn request(root: &Path, operation: BeadOperation) -> BeadComposeRequest {
        let template = root.join("example.formula.toml.j2");
        fs::write(
            &template,
            "{% for person in people %}- {{{ person.name }}}\\n{% endfor %}runtime = \"{{ bead_var }}\"\\n",
        )
        .expect("write template");
        BeadComposeRequest {
            allowed_roots: Vec::new(),
            schema: String::from(BEADS_SCHEMA_V1),
            operation,
            working_directory: root.into(),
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
        let root_guard = workspace();
        let root = fs::canonicalize(&root_guard).unwrap();
        let mut request = request(&root, BeadOperation::PreviewAttach);
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
        request.bead_variables.clear();
        fs::write(&request.template, "formula = \"example\"\n").unwrap();
        let mut diagnostics = Vec::new();
        let receipt =
            super::execute_with_runner_and_diagnostics(&request, &FailingCook, &mut |error| {
                assert!(!error.to_string().contains(".sc-compose-input-"));
                diagnostics
                    .push(serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap());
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
            let root_guard = workspace();
            let root = fs::canonicalize(&root_guard).unwrap();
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
            let receipt =
                super::execute_with_runner_and_diagnostics(&request, &runner, &mut |error| {
                    assert_eq!(error.code(), crate::codes::BEADS_GRAPH_APPLY_FAILED);
                    assert!(!error.to_string().contains(".sc-compose-input-"));
                    diagnostics
                        .push(serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap());
                })
                .unwrap();
            let public = public_path_display(&PathBuf::from(format!(
                "{}.graph.json",
                request.rendered_formula.display()
            )));
            assert_eq!(diagnostics.len(), 1);
            let error = &diagnostics[0];
            assert_eq!(error["details"]["graph_command"]["command"][3], public);
            assert!(
                error["details"]["graph_command"]["cause"]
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
        let root_guard = workspace();
        let root = fs::canonicalize(&root_guard).unwrap();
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
        let receipt = super::execute_with_runner_and_diagnostics(&request, &runner, &mut |error| {
            diagnostics.push(serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap());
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
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn attach_output_refusal_retains_exact_path_in_typed_diagnostic() {
        for operation in [BeadOperation::PreviewAttach, BeadOperation::Attach] {
            let root_guard = workspace();
            let root = fs::canonicalize(&root_guard).unwrap();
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
            let receipt =
                super::execute_with_runner_and_diagnostics(&request, &runner, &mut |error| {
                    assert_eq!(error.code(), crate::codes::BEADS_GRAPH_PLAN_PATH_INVALID);
                    assert!(error.message().contains(&*public.display().to_string()));
                    diagnostics
                        .push(serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap());
                })
                .unwrap();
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
        let receipt = super::execute_with_runner_and_diagnostics(&request, &runner, &mut |error| {
            assert_eq!(error.code(), crate::codes::BEADS_GRAPH_PARENT_NOT_FOUND);
            assert_eq!(
                error.message(),
                crate::codes::beads_graph_parent_not_found("nosuch").message()
            );
            diagnostics.push(serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap());
        })
        .unwrap();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0]["details"],
            json!({"parent":"nosuch", "stage":"preview_attach"})
        );
        let wire = serde_json::to_value(&receipt).unwrap();
        assert_eq!(
            wire["outcome"],
            json!({"refused":{"code":"BEADS_GRAPH_PARENT_NOT_FOUND"}})
        );
        assert!(wire.get("error").is_none());
        assert!(wire.get("diagnostics").is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn output_path_error_in_preflight_has_request_stage() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula = root.join("missing/output.formula.toml");
        let error = crate::execute(super::ExecuteInput::new(
            &request,
            &bd_options(),
            &FakeRunner::default(),
        ))
        .unwrap_err();
        assert_eq!(error.code(), crate::codes::BEADS_OUTPUT_PATH_INVALID);
        assert_eq!(crate::error_stage(&error), Some(crate::BeadStage::Request));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn receipt_diagnostic_is_the_document() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::PreviewAttach);
        request.parent = Some(crate::BeadId::new("nosuch").unwrap());
        request.ref_ = Some(crate::GraphRef::new("r").unwrap());
        request.bead_variables.clear();
        fs::write(&request.template, "formula = \"example\"\n").unwrap();
        let outputs = || {
            [
                success(
                    r#"{"formula":"example","type":"workflow","steps":[{"id":"a","title":"A"}]}"#,
                ),
                success("[]"),
            ]
        };
        let mut expected = String::new();
        super::execute_with_runner_and_diagnostics(
            &request,
            &FakeRunner::with_outputs(outputs()),
            &mut |error| {
                expected = error.to_json();
            },
        )
        .unwrap();
        let outcome = super::execute(super::ExecuteInput::new(
            &request,
            &bd_options(),
            &FakeRunner::with_outputs(outputs()),
        ))
        .unwrap();
        let diagnostic = outcome
            .diagnostics
            .first()
            .expect("diagnostic from real execution");
        assert_eq!(diagnostic.error.as_ref().unwrap().0.get(), expected);
        let document: serde_json::Value = serde_json::from_str(&expected).unwrap();
        assert_eq!(diagnostic.code, document["code"]);
        assert_eq!(diagnostic.message, document["message"]);
        assert_eq!(diagnostic.details.as_ref().unwrap(), &document["details"]);
        assert_eq!(
            diagnostic.recovery.as_deref(),
            document["hints"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()
                .as_str()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn render_keeps_beads_runtime_placeholders_and_renders_structured_values() {
        let root = workspace();
        let result = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::Render),
            &bd_options(),
            &FakeRunner::default(),
        ))
        .map(|outcome| outcome.receipt)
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
        let result = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::Validate),
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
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
        let result = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::PreviewPour),
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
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
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::Validate),
            &bd_options(),
            &UnavailableRunner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("missing executable must fail");
        assert_eq!(crate::error_code(&error), "BEADS_BD_UNAVAILABLE");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn invalid_process_arguments_are_not_misattributed_as_bd_unavailable() {
        let root = workspace();
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::Validate),
            &bd_options(),
            &InvalidInputRunner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("invalid process arguments must fail distinctly");
        assert_eq!(error.code(), crate::codes::BEADS_PROCESS_ARGUMENT_INVALID);
        assert!(
            error
                .message()
                .contains(&*Path::new("fake-bd").display().to_string())
        );
        assert_eq!(crate::error_code(&error), "BEADS_PROCESS_ARGUMENT_INVALID");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn bounded_process_output_failure_is_typed_and_names_the_stage() {
        let root = workspace();
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::Validate),
            &bd_options(),
            &OutputLimitRunner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("output limit must be a typed failure");
        assert_eq!(error.code(), crate::codes::BEADS_PROCESS_OUTPUT_LIMIT);
        assert_eq!(
            error.message(),
            crate::error::process_output_limit(
                crate::BeadStage::Validate,
                crate::runner::PROCESS_OUTPUT_LIMIT_BYTES
            )
            .message()
        );
        assert_eq!(crate::error_stage(&error), Some(crate::BeadStage::Validate));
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

                let receipt = crate::execute::execute(crate::execute::ExecuteInput::new(
                    &request,
                    &bd_options(),
                    &runner,
                ))
                .map(|outcome| outcome.receipt)
                .expect("receipt");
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
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request(&root, BeadOperation::Pour),
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("authorization must be rejected");
        assert_eq!(crate::error_code(&error), "BEADS_POUR_AUTH_REQUIRED");
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn request_preconditions_reject_without_spawning_bd() {
        let root = workspace();
        let assert_rejected = |request: &BeadComposeRequest, expected_code: &str| {
            let runner = FakeRunner::default();
            let error = crate::execute::execute(crate::execute::ExecuteInput::new(
                request,
                &bd_options(),
                &runner,
            ))
            .map(|outcome| outcome.receipt)
            .expect_err("request precondition must be rejected");
            assert_eq!(crate::error_code(&error), expected_code);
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
    fn revision_preamble_rejects_invalid_bead_variable_before_rendering() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::PreviewRepour);
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        request
            .bead_variables
            .insert(String::from("?bad"), String::from("value"));
        let runner = FakeRunner::default();
        let error = super::execute(crate::ExecuteInput::new(
            &request,
            &crate::BeadExecutionOptions {
                render_by: crate::BeadRenderBy::ScCompose,
                strict: false,
            },
            &runner,
        ))
        .expect_err("revision must validate merged Beads variables");
        assert_eq!(crate::error_code(&error), "BEADS_VARIABLE_KEY_INVALID");
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn revision_pour_authorization_still_precedes_invalid_variable_validation() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Pour);
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        request
            .bead_variables
            .insert(String::from("?bad"), String::from("value"));
        let runner = FakeRunner::default();
        let error = super::execute(crate::ExecuteInput::new(
            &request,
            &crate::BeadExecutionOptions {
                render_by: crate::BeadRenderBy::ScCompose,
                strict: false,
            },
            &runner,
        ))
        .expect_err("authorization must retain precedence");
        assert_eq!(crate::error_code(&error), "BEADS_POUR_AUTH_REQUIRED");
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn invalid_bead_keys_precede_invalid_values_in_later_keys() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request
            .bead_variables
            .insert(String::from("z_valid"), String::from("invalid\0value"));
        request
            .bead_variables
            .insert(String::from("é-invalid"), String::from("value"));

        let error = super::validate_request_preamble(&request, crate::BeadRenderBy::Bd, true)
            .expect_err("all keys must be checked before any value");

        assert_eq!(
            crate::error_code(&error),
            "BEADS_VARIABLE_KEY_INVALID",
            "the bad key follows the NUL value in BTreeMap order"
        );
        fs::remove_dir_all(root).expect("cleanup");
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
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("final output symlink must be rejected");

        assert_eq!(error.code(), crate::codes::BEADS_OUTPUT_PATH_SYMLINK);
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
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("final output symlink must be rejected");

        assert_eq!(error.code(), crate::codes::BEADS_OUTPUT_PATH_SYMLINK);
        assert_eq!(
            fs::read_to_string(&target).expect("read target"),
            "keep this content"
        );
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup root");
        fs::remove_dir_all(outside).expect("cleanup outside");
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

        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &StdProcessRunner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("a NUL-poisoned bead variable value must be rejected");

        assert_eq!(error.code(), crate::codes::BEADS_VARIABLE_VALUE_INVALID);
        assert_eq!(
            error.message(),
            crate::error::variable_value_invalid("payload", "legit\u{0}withnul").message()
        );
        assert_eq!(crate::error_code(&error), "BEADS_VARIABLE_VALUE_INVALID");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn fuzz_012_relative_rendered_formula_is_under_working_directory() {
        let root = workspace();
        let mut request = request(&root, BeadOperation::Render);
        request.rendered_formula = PathBuf::from("nested/output.formula.toml");
        fs::create_dir_all(root.join("nested")).expect("output directory");
        let receipt = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &bd_options(),
            &FakeRunner::default(),
        ))
        .map(|outcome| outcome.receipt)
        .expect("render receipt");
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
        present_snapshot_paths(&mut stages, snapshot, source);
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
        assert_eq!(crate::error_code(error), code);
        let display = error.to_string();
        let json = error.to_json();
        for text in [&display, &json] {
            assert!(
                text.contains(MARKER),
                "path bypassed public_path_display: {text}"
            );
            assert!(!text.contains(r"\\?\"), "verbatim prefix leaked: {text}");
        }
    }

    fn run(request: &crate::BeadComposeRequest) -> BeadComposeError {
        crate::execute::execute(crate::execute::ExecuteInput::new(
            request,
            &super::tests::bd_options(),
            &FakeRunner::default(),
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("request must be rejected")
    }

    #[test]
    fn graph_cook_echoed_public_snapshot_spelling_is_redacted() {
        struct EchoFailingCook;
        impl crate::ProcessRunner for EchoFailingCook {
            fn run(&self, spec: &crate::CommandSpec) -> std::io::Result<crate::ProcessOutput> {
                assert_eq!(spec.args[0], "cook");
                assert!(spec.args[1].starts_with(MARKER));
                assert!(spec.args[1].contains(".sc-compose-input-"));
                let mut output = super::tests::success("");
                output.exit_status = Some(3);
                output.stderr = format!("cannot cook {}\n", spec.args[1]);
                Ok(output)
            }
        }
        let root_guard = workspace();
        let root = fs::canonicalize(&root_guard).unwrap();
        let mut request = request(&root, BeadOperation::PreviewAttach);
        request.parent = Some(crate::BeadId::new("proj-1").unwrap());
        request.ref_ = Some(crate::GraphRef::new("chain").unwrap());
        request.bead_variables.clear();
        fs::write(&request.template, "formula = \"example\"\n").unwrap();
        let _guard = MarkerGuard::install();
        let mut diagnostics = Vec::new();
        let receipt =
            super::execute_with_runner_and_diagnostics(&request, &EchoFailingCook, &mut |error| {
                assert!(!error.to_string().contains(".sc-compose-input-"), "{error}");
                diagnostics
                    .push(serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap());
            })
            .unwrap();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0]["code"], "BEADS_COOK_FAILED");
        let public = crate::paths::public_path_display(&request.rendered_formula);
        assert!(
            diagnostics[0]["message"]
                .as_str()
                .unwrap()
                .contains(&format!("cannot cook {public}")),
            "{:?}",
            diagnostics[0]
        );
        let wire = serde_json::to_string(&(receipt, diagnostics)).unwrap();
        assert!(!wire.contains(".sc-compose-input-"), "{wire}");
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
        let runner = FakeRunner::default();
        let error = crate::execute::execute(crate::execute::ExecuteInput::new(
            &request,
            &super::tests::bd_options(),
            &runner,
        ))
        .map(|outcome| outcome.receipt)
        .expect_err("non-UTF-8 path must be rejected");
        assert_eq!(error.code(), crate::codes::BEADS_PATH_NOT_UTF8);
        assert_public(&error, "BEADS_PATH_NOT_UTF8");
        assert!(runner.calls.lock().expect("calls lock").is_empty());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn snapshot_output_error_uses_public_path() {
        let _guard = MarkerGuard::install();
        let error = crate::snapshot::output_error(
            std::path::Path::new("/work/rendered.formula.toml"),
            crate::error::render_failed("boom", None),
        );
        assert_public(&error, "BEADS_OUTPUT_PATH_INVALID");
    }
}
