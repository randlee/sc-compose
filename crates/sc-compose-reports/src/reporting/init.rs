use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error;
use sc_composer::{
    ComposeMode, ComposePolicy, ComposeRequest, CompositionObserver, ConfiningRoot, Diagnostic,
    compose_with_observer,
};
use serde::Serialize;

use crate::ReportsError;
use crate::reporting::output::{
    FinalizeReportRequest, MaterializedReport, finalize_report_outputs,
};
use crate::reporting::path::{canonicalize_root, resolve_relative_path};
use crate::reporting::scaffold::write_report_scaffold;
use crate::reporting::scaffold_constants::SMOKE_ENTRYPOINT_RELATIVE_PATH;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportsInitResult {
    #[serde(serialize_with = "crate::path_utils::serialize_path")]
    pub workspace_root: PathBuf,
    pub created_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportsSmokeResult {
    #[serde(flatten)]
    pub report: MaterializedReport,
    #[serde(skip_serializing)]
    pub warnings: Vec<Diagnostic>,
}

pub(crate) fn finalize_with_context(
    root: &Path,
    request: &FinalizeReportRequest,
    context: &str,
) -> Result<MaterializedReport, ReportsError> {
    finalize_report_outputs(root, request).map_err(|error| error::classify(error, context))
}

pub fn init_report_scaffold(root: &Path) -> Result<ReportsInitResult, ReportsError> {
    let workspace_root = canonicalize_root(root)?;

    let created_paths = write_report_scaffold(&workspace_root)?;
    Ok(ReportsInitResult {
        workspace_root,
        created_paths,
    })
}

pub fn run_smoke_report(
    root: &Path,
    options: crate::ReportsSmokeOptions,
    observer: &mut dyn CompositionObserver,
) -> Result<ReportsSmokeResult, ReportsError> {
    let crate::ReportsSmokeOptions {
        fixture,
        vars,
        archive,
        allowed_roots,
        skipped_roots,
        root_labels,
    } = options;
    let workspace_root = canonicalize_root(root)?;
    let fixture_path = resolve_relative_path(&workspace_root, &fixture)?;
    let vars_path = resolve_relative_path(&workspace_root, &vars)?;
    let template_path = fixture_path
        .strip_prefix(&workspace_root)
        .map_err(|error| {
            sc_error::Error::argument(
                "fixture",
                "a path under the workspace root",
                fixture_path.display(),
            )
            .with_source(error)
        })?;

    let mut request = ComposeRequest {
        runtime: None,
        mode: ComposeMode::File {
            template_path: template_path.to_path_buf(),
        },
        root: ConfiningRoot::new(&workspace_root)?,
        vars_input: sc_composer::load_var_file(&vars_path)?,
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy: ComposePolicy::default(),
    };

    request.policy.allowed_roots.extend(allowed_roots);
    request.policy.resolver_policy.skipped_roots = skipped_roots;
    request.policy.resolver_policy.root_labels = root_labels;
    let result = compose_with_observer(&request, observer)?;
    let entrypoint = workspace_root.join(SMOKE_ENTRYPOINT_RELATIVE_PATH);
    crate::path_utils::write_creating_parent(&entrypoint, result.rendered_text.as_bytes())?;

    let artifacts = vec![PathBuf::from(SMOKE_ENTRYPOINT_RELATIVE_PATH)];
    let materialized = finalize_with_context(
        &workspace_root,
        &FinalizeReportRequest {
            report_id: "smoke".to_owned(),
            kind: "smoke".to_owned(),
            status: "pass".to_owned(),
            entrypoint: PathBuf::from(SMOKE_ENTRYPOINT_RELATIVE_PATH),
            artifacts,
            archive,
        },
        "failed to materialize smoke report outputs",
    )?;
    Ok(ReportsSmokeResult {
        report: materialized,
        warnings: result.warnings,
    })
}
