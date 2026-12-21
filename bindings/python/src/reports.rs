//! Thin report-library adapters with native serialized result fields.

use std::path::PathBuf;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use sc_compose_reports as reports;

use crate::convert::{arg, arg_error, arg_opt, arg_or, json_to_py};
use crate::errors::{compose_error_to_pyerr, serde_failure};

fn serialized(value: &impl serde::Serialize) -> Result<serde_json::Value, crate::convert::Fail> {
    serde_json::to_value(value).map_err(serde_failure("failed to serialize report result"))
}

macro_rules! report_result {
    ($wrapper:ident, $name:literal, $native:ty, $($field:ident),+ $(,)?) => {
        #[pyclass(name = $name, frozen)]
        struct $wrapper { data: serde_json::Value }
        impl $wrapper {
            fn from_native(value: &$native) -> PyResult<Self> {
                Ok(Self { data: serialized(value)? })
            }
        }
        #[pymethods]
        impl $wrapper {
            $(#[getter]
            fn $field(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                let value = self.data.get(stringify!($field))
                    .ok_or_else(|| PyAttributeError::new_err(stringify!($field)))?;
                json_to_py(py, value)
            })+
        }
    };
}

report_result!(
    PyReportsInitResult,
    "ReportsInitResult",
    reports::ReportsInitResult,
    workspace_root,
    created_paths
);
report_result!(
    PyReportsSmokeResult,
    "ReportsSmokeResult",
    reports::ReportsSmokeResult,
    report_id,
    kind,
    produced_at,
    status,
    entrypoint,
    metadata,
    artifacts,
    archived_artifacts,
    warnings
);
report_result!(
    PyReportIndex,
    "ReportIndex",
    reports::ReportIndex,
    report_count,
    entries
);
report_result!(
    PyReportVerifyResult,
    "ReportVerifyResult",
    reports::ReportVerifyResult,
    required_count,
    verified_count
);
report_result!(
    PyReportCatalog,
    "ReportCatalog",
    reports::ReportCatalog,
    catalog_path,
    report_count,
    reports
);
report_result!(
    PyRenderManyResult,
    "RenderManyResult",
    reports::RenderManyResult,
    manifest_path,
    output_count,
    entries,
    generated_outputs
);
report_result!(
    PyMaterializedReport,
    "MaterializedReport",
    reports::MaterializedReport,
    report_id,
    kind,
    produced_at,
    status,
    entrypoint,
    metadata,
    artifacts,
    archived_artifacts
);
report_result!(
    PyPublishManifestResult,
    "PublishManifestResult",
    reports::PublishManifestResult,
    manifest_path,
    report_count,
    manifest
);

fn smoke_result(value: &reports::ReportsSmokeResult) -> PyResult<PyReportsSmokeResult> {
    let mut result = PyReportsSmokeResult::from_native(value)?;
    result.data["warnings"] = serialized(&value.warnings)?;
    Ok(result)
}

#[pyfunction]
fn reports_init(root: &Bound<'_, PyAny>) -> PyResult<PyReportsInitResult> {
    let root: PathBuf = arg("reports_init.root", root)?;
    let value = reports::reports_init(&root).map_err(compose_error_to_pyerr)?;
    PyReportsInitResult::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, fixture, vars, archive=None), text_signature = "(root, *, fixture, vars, archive=False)")]
fn reports_smoke(
    py: Python<'_>,
    root: &Bound<'_, PyAny>,
    fixture: &Bound<'_, PyAny>,
    vars: &Bound<'_, PyAny>,
    archive: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyReportsSmokeResult> {
    let root: PathBuf = arg("reports_smoke.root", root)?;
    let fixture: PathBuf = arg("reports_smoke.fixture", fixture)?;
    let vars: PathBuf = arg("reports_smoke.vars", vars)?;
    let archive: bool = arg_or("reports_smoke.archive", archive, false)?;
    let root_path = root;
    let confined = sc_composer::ConfiningRoot::new(&root_path).map_err(compose_error_to_pyerr)?;
    let mut policy = sc_composer::ComposePolicy::default();
    crate::config::apply_config(py, &confined, &mut policy)?;
    let value = reports::reports_smoke(
        &root_path,
        reports::ReportsSmokeOptions {
            fixture,
            vars,
            archive,
            allowed_roots: policy.allowed_roots,
            skipped_roots: policy.resolver_policy.skipped_roots,
            root_labels: policy.resolver_policy.root_labels,
        },
        &mut sc_composer::NoopObserver,
    )
    .map_err(compose_error_to_pyerr)?;
    smoke_result(&value)
}

#[pyfunction]
fn reports_index(root: &Bound<'_, PyAny>) -> PyResult<PyReportIndex> {
    let root: PathBuf = arg("reports_index.root", root)?;
    let value = reports::reports_index(&root).map_err(compose_error_to_pyerr)?;
    PyReportIndex::from_native(&value)
}

#[pyfunction]
fn reports_verify(root: &Bound<'_, PyAny>) -> PyResult<PyReportVerifyResult> {
    let root: PathBuf = arg("reports_verify.root", root)?;
    let value = reports::reports_verify(&root).map_err(compose_error_to_pyerr)?;
    PyReportVerifyResult::from_native(&value)
}

#[pyfunction]
fn report_catalog(root: &Bound<'_, PyAny>) -> PyResult<PyReportCatalog> {
    let root: PathBuf = arg("report_catalog.root", root)?;
    let value = reports::report_catalog(&root).map_err(compose_error_to_pyerr)?;
    PyReportCatalog::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, id, glob, output_dir, template=None, family=None))]
fn report_render_many(
    root: &Bound<'_, PyAny>,
    id: &Bound<'_, PyAny>,
    glob: &Bound<'_, PyAny>,
    output_dir: &Bound<'_, PyAny>,
    template: Option<&Bound<'_, PyAny>>,
    family: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyRenderManyResult> {
    let root: PathBuf = arg("report_render_many.root", root)?;
    let id: String = arg("report_render_many.id", id)?;
    let glob: String = arg("report_render_many.glob", glob)?;
    let output_dir: PathBuf = arg("report_render_many.output_dir", output_dir)?;
    let template_value = template;
    let template: Option<String> = arg_opt("report_render_many.template", template)?;
    let family: Option<String> = arg_opt("report_render_many.family", family)?;
    let _ = id;
    if let (Some(template), Some(_)) = (template_value, family.as_ref()) {
        return Err(arg_error("report_render_many.template_without_family", template, None).into());
    }
    let template = template
        .map(reports::TemplateChoice::Selector)
        .or_else(|| family.map(reports::TemplateChoice::Family));
    let value = reports::report_render_many(
        &root,
        &reports::SourceSetDefinition {
            glob,
            template,
            output_dir,
        },
    )
    .map_err(compose_error_to_pyerr)?;
    PyRenderManyResult::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, report_id, kind, status=None, entrypoint, artifacts=None, archive=None), text_signature = "(root, *, report_id, kind, status='pass', entrypoint, artifacts=(), archive=False)")]
fn reports_finalize(
    root: &Bound<'_, PyAny>,
    report_id: &Bound<'_, PyAny>,
    kind: &Bound<'_, PyAny>,
    status: Option<&Bound<'_, PyAny>>,
    entrypoint: &Bound<'_, PyAny>,
    artifacts: Option<&Bound<'_, PyAny>>,
    archive: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyMaterializedReport> {
    let root: PathBuf = arg("reports_finalize.root", root)?;
    let report_id: String = arg("reports_finalize.report_id", report_id)?;
    let kind: String = arg("reports_finalize.kind", kind)?;
    let status: String = arg_or("reports_finalize.status", status, "pass".to_owned())?;
    let entrypoint: PathBuf = arg("reports_finalize.entrypoint", entrypoint)?;
    let artifacts: Vec<PathBuf> = arg_or("reports_finalize.artifacts", artifacts, Vec::new())?;
    let archive: bool = arg_or("reports_finalize.archive", archive, false)?;
    let value = reports::reports_finalize(
        &root,
        reports::ReportsFinalizeOptions {
            report_id,
            kind,
            status,
            entrypoint,
            artifacts,
            archive,
        },
    )
    .map_err(compose_error_to_pyerr)?;
    PyMaterializedReport::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, spec_path, archive=None), text_signature = "(root, *, spec_path, archive=False)")]
fn reports_render_spec(
    root: &Bound<'_, PyAny>,
    spec_path: &Bound<'_, PyAny>,
    archive: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyReportsSmokeResult> {
    let root: PathBuf = arg("reports_render_spec.root", root)?;
    let spec_path: PathBuf = arg("reports_render_spec.spec_path", spec_path)?;
    let archive: bool = arg_or("reports_render_spec.archive", archive, false)?;
    let value = reports::reports_render_spec(
        &root,
        reports::ReportsRenderSpecOptions { spec_path, archive },
    )
    .map_err(compose_error_to_pyerr)?;
    smoke_result(&value)
}

#[pyfunction]
fn reports_publish_manifest(root: &Bound<'_, PyAny>) -> PyResult<PyPublishManifestResult> {
    let root: PathBuf = arg("reports_publish_manifest.root", root)?;
    let value = reports::reports_publish_manifest(&root).map_err(compose_error_to_pyerr)?;
    PyPublishManifestResult::from_native(&value)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyReportsInitResult>()?;
    module.add_class::<PyReportsSmokeResult>()?;
    module.add_class::<PyReportIndex>()?;
    module.add_class::<PyReportVerifyResult>()?;
    module.add_class::<PyReportCatalog>()?;
    module.add_class::<PyRenderManyResult>()?;
    module.add_class::<PyMaterializedReport>()?;
    module.add_class::<PyPublishManifestResult>()?;
    module.add_function(wrap_pyfunction!(reports_init, module)?)?;
    module.add_function(wrap_pyfunction!(reports_smoke, module)?)?;
    module.add_function(wrap_pyfunction!(reports_index, module)?)?;
    module.add_function(wrap_pyfunction!(reports_verify, module)?)?;
    module.add_function(wrap_pyfunction!(report_catalog, module)?)?;
    module.add_function(wrap_pyfunction!(report_render_many, module)?)?;
    module.add_function(wrap_pyfunction!(reports_finalize, module)?)?;
    module.add_function(wrap_pyfunction!(reports_render_spec, module)?)?;
    module.add_function(wrap_pyfunction!(reports_publish_manifest, module)?)?;
    Ok(())
}
