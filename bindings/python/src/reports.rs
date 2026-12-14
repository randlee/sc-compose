//! Thin report-library adapters with native serialized result fields.

use std::path::PathBuf;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use sc_compose_reports as reports;

use crate::convert::{coerce_path_like, json_to_py};
use crate::errors::{config_error, reports_error_to_pyerr};

fn serialized(value: &impl serde::Serialize) -> PyResult<serde_json::Value> {
    serde_json::to_value(value)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))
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

fn path(value: &Bound<'_, PyAny>) -> PyResult<PathBuf> {
    Ok(PathBuf::from(coerce_path_like(value)?))
}

#[pyfunction]
fn reports_init(root: &Bound<'_, PyAny>) -> PyResult<PyReportsInitResult> {
    let value = reports::reports_init(&path(root)?, reports::ReportsInitOptions)
        .map_err(reports_error_to_pyerr)?;
    PyReportsInitResult::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, fixture, vars, archive=false))]
fn reports_smoke(
    root: &Bound<'_, PyAny>,
    fixture: &Bound<'_, PyAny>,
    vars: &Bound<'_, PyAny>,
    archive: bool,
) -> PyResult<PyReportsSmokeResult> {
    let root_path = path(root)?;
    let confined = sc_composer::ConfiningRoot::new(&root_path)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    let mut policy = sc_composer::ComposePolicy::default();
    crate::config::apply_config(root.py(), &confined, &mut policy)?;
    let value = reports::reports_smoke(
        &root_path,
        reports::ReportsSmokeOptions {
            fixture: path(fixture)?,
            vars: path(vars)?,
            archive,
            allowed_roots: policy.allowed_roots,
        },
        &mut sc_composer::NoopObserver,
    )
    .map_err(reports_error_to_pyerr)?;
    smoke_result(&value)
}

#[pyfunction]
fn reports_index(root: &Bound<'_, PyAny>) -> PyResult<PyReportIndex> {
    let value = reports::reports_index(&path(root)?, reports::ReportsIndexOptions)
        .map_err(reports_error_to_pyerr)?;
    PyReportIndex::from_native(&value)
}

#[pyfunction]
fn reports_verify(root: &Bound<'_, PyAny>) -> PyResult<PyReportVerifyResult> {
    let value = reports::reports_verify(&path(root)?, reports::ReportsVerifyOptions)
        .map_err(reports_error_to_pyerr)?;
    PyReportVerifyResult::from_native(&value)
}

#[pyfunction]
fn report_catalog(root: &Bound<'_, PyAny>) -> PyResult<PyReportCatalog> {
    let value = reports::report_catalog(&path(root)?).map_err(reports_error_to_pyerr)?;
    PyReportCatalog::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, id, glob, output_dir, template=None, family=None))]
fn report_render_many(
    root: &Bound<'_, PyAny>,
    id: &str,
    glob: &str,
    output_dir: &Bound<'_, PyAny>,
    template: Option<&str>,
    family: Option<&str>,
) -> PyResult<PyRenderManyResult> {
    if template.is_some() && family.is_some() {
        return Err(config_error(
            "template and family are mutually exclusive".to_owned(),
            Some("ERR_CONFIG_PARSE"),
        ));
    }
    let template = template
        .map(|value| reports::TemplateChoice::Selector(value.to_owned()))
        .or_else(|| family.map(|value| reports::TemplateChoice::Family(value.to_owned())));
    let value = reports::report_render_many(
        &path(root)?,
        reports::ReportRenderManyOptions {
            source_set: reports::SourceSetDefinition {
                id: id.to_owned(),
                glob: glob.to_owned(),
                template,
                output_dir: path(output_dir)?,
            },
        },
    )
    .map_err(reports_error_to_pyerr)?;
    PyRenderManyResult::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, report_id, kind, status="pass", entrypoint, artifacts=Vec::new(), archive=false), text_signature = "(root, *, report_id, kind, status='pass', entrypoint, artifacts=(), archive=False)")]
fn reports_finalize(
    root: &Bound<'_, PyAny>,
    report_id: &str,
    kind: &str,
    status: &str,
    entrypoint: &Bound<'_, PyAny>,
    artifacts: Vec<Bound<'_, PyAny>>,
    archive: bool,
) -> PyResult<PyMaterializedReport> {
    let artifacts = artifacts
        .into_iter()
        .map(|item| path(&item))
        .collect::<PyResult<Vec<_>>>()?;
    let value = reports::reports_finalize(
        &path(root)?,
        reports::ReportsFinalizeOptions {
            report_id: report_id.to_owned(),
            kind: kind.to_owned(),
            status: status.to_owned(),
            entrypoint: path(entrypoint)?,
            artifacts,
            archive,
        },
    )
    .map_err(reports_error_to_pyerr)?;
    PyMaterializedReport::from_native(&value)
}

#[pyfunction]
#[pyo3(signature = (root, *, spec_path, archive=false))]
fn reports_render_spec(
    root: &Bound<'_, PyAny>,
    spec_path: &Bound<'_, PyAny>,
    archive: bool,
) -> PyResult<PyReportsSmokeResult> {
    let value = reports::reports_render_spec(
        &path(root)?,
        reports::ReportsRenderSpecOptions {
            spec_path: path(spec_path)?,
            archive,
        },
    )
    .map_err(reports_error_to_pyerr)?;
    smoke_result(&value)
}

#[pyfunction]
fn reports_publish_manifest(root: &Bound<'_, PyAny>) -> PyResult<PyPublishManifestResult> {
    let value =
        reports::reports_publish_manifest(&path(root)?, reports::ReportsPublishManifestOptions)
            .map_err(reports_error_to_pyerr)?;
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
