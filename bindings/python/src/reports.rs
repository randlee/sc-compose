//! Thin report-library adapters with native serialized result fields.

use std::path::PathBuf;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use sc_compose_reports as reports;

use crate::convert::{Fail, arg, arg_error, arg_opt, arg_or, json_to_py};
use crate::errors::{outcome_fns, serde_failure};

fn serialized(value: &impl serde::Serialize) -> Result<serde_json::Value, crate::convert::Fail> {
    serde_json::to_value(value).map_err(serde_failure("failed to serialize report result"))
}

macro_rules! report_result {
    ($wrapper:ident, $name:literal, $native:ty, $($field:ident),+ $(,)?) => {
        #[pyclass(name = $name, frozen)]
        struct $wrapper { data: serde_json::Value }
        impl $wrapper {
            fn from_native(value: &$native) -> Result<Self, Fail> {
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

fn smoke_result(value: &reports::ReportsSmokeResult) -> Result<PyReportsSmokeResult, Fail> {
    let mut result = PyReportsSmokeResult::from_native(value)?;
    result.data["warnings"] = serialized(&value.warnings)?;
    Ok(result)
}

outcome_fns! {
    #[pyfunction]
    fn reports_init(root: &Bound<'_, PyAny>) -> PyReportsInitResult {
        let root: PathBuf = arg("reports_init.root", root)?;
        let value = reports::reports_init(&root)?;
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
    ) -> PyReportsSmokeResult {
        let root: PathBuf = arg("reports_smoke.root", root)?;
        let fixture: PathBuf = arg("reports_smoke.fixture", fixture)?;
        let vars: PathBuf = arg("reports_smoke.vars", vars)?;
        let archive: bool = arg_or("reports_smoke.archive", archive, false)?;
        let root_path = root;
        let confined = sc_composer::ConfiningRoot::new(&root_path)?;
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
        )?;
        smoke_result(&value)
    }

    #[pyfunction]
    fn reports_index(root: &Bound<'_, PyAny>) -> PyReportIndex {
        let root: PathBuf = arg("reports_index.root", root)?;
        let value = reports::reports_index(&root)?;
        PyReportIndex::from_native(&value)
    }

    #[pyfunction]
    fn reports_verify(root: &Bound<'_, PyAny>) -> PyReportVerifyResult {
        let root: PathBuf = arg("reports_verify.root", root)?;
        let value = reports::reports_verify(&root)?;
        PyReportVerifyResult::from_native(&value)
    }

    #[pyfunction]
    fn report_catalog(root: &Bound<'_, PyAny>) -> PyReportCatalog {
        let root: PathBuf = arg("report_catalog.root", root)?;
        let value = reports::report_catalog(&root)?;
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
    ) -> PyRenderManyResult {
        let root: PathBuf = arg("report_render_many.root", root)?;
        let id: String = arg("report_render_many.id", id)?;
        let glob: String = arg("report_render_many.glob", glob)?;
        let output_dir: PathBuf = arg("report_render_many.output_dir", output_dir)?;
        let template_value = template;
        let template: Option<String> = arg_opt("report_render_many.template", template)?;
        let family: Option<String> = arg_opt("report_render_many.family", family)?;
        let _ = id;
        if let (Some(template), Some(_)) = (template_value, family.as_ref()) {
            return Err(arg_error("report_render_many.template_without_family", template, None));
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
        )?;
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
    ) -> PyMaterializedReport {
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
        )?;
        PyMaterializedReport::from_native(&value)
    }

    #[pyfunction]
    #[pyo3(signature = (root, *, spec_path, archive=None), text_signature = "(root, *, spec_path, archive=False)")]
    fn reports_render_spec(
        root: &Bound<'_, PyAny>,
        spec_path: &Bound<'_, PyAny>,
        archive: Option<&Bound<'_, PyAny>>,
    ) -> PyReportsSmokeResult {
        let root: PathBuf = arg("reports_render_spec.root", root)?;
        let spec_path: PathBuf = arg("reports_render_spec.spec_path", spec_path)?;
        let archive: bool = arg_or("reports_render_spec.archive", archive, false)?;
        let value = reports::reports_render_spec(
            &root,
            reports::ReportsRenderSpecOptions { spec_path, archive },
        )?;
        smoke_result(&value)
    }

    #[pyfunction]
    fn reports_publish_manifest(root: &Bound<'_, PyAny>) -> PyPublishManifestResult {
        let root: PathBuf = arg("reports_publish_manifest.root", root)?;
        let value = reports::reports_publish_manifest(&root)?;
        PyPublishManifestResult::from_native(&value)
    }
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

#[cfg(test)]
mod tests {
    use pyo3::prelude::*;
    use pyo3::types::PyDict;

    #[test]
    fn every_registered_report_route_returns_an_argument_document() {
        Python::initialize();
        Python::attach(|py| {
            let module = PyModule::new(py, "report_guard_tests").unwrap();
            super::register(&module).unwrap();
            let globals = PyDict::new(py);
            globals.set_item("reports", &module).unwrap();
            globals
                .set_item("ScError", py.get_type::<crate::errors::PyScError>())
                .unwrap();
            py.run(
                cr"import json
bad = object()
cases = [
 ('reports_init', {}),
 ('reports_smoke', {'fixture': 'fixture', 'vars': 'vars'}),
 ('reports_index', {}),
 ('reports_verify', {}),
 ('report_catalog', {}),
 ('report_render_many', {'id': 'report', 'glob': '*.json', 'output_dir': 'out'}),
 ('reports_finalize', {'report_id': 'report', 'kind': 'test', 'entrypoint': 'index.html'}),
 ('reports_render_spec', {'spec_path': 'spec.json'}),
 ('reports_publish_manifest', {}),
]
assert {name for name, _ in cases} == {name for name in dir(reports) if callable(getattr(reports, name)) and not isinstance(getattr(reports, name), type)}
for name, options in cases:
 value = getattr(reports, name)(bad, **options)
 assert type(value) is ScError, name
 document = json.loads(value.to_json())
 assert document['code'] == value.code == 'ERR_ARGUMENT', name
 assert document['class'] == value.class_name == 'ARGUMENT', name
 assert document['severity'] == value.severity == 'error', name
 assert document['message'] == value.message == str(value), name
 assert document['details'] == value.details, name
 assert value.details['argument'] == {'name': 'root', 'expected': 'a path', 'given': 'object'}, name
 assert document['hints'] == value.hints and value.hints, name
 assert document['cause'] == value.cause and value.cause[0]['message'].startswith('TypeError:'), name
",
                Some(&globals),
                None,
            )
            .unwrap();
        });
    }

    #[test]
    fn report_catalog_failure_keeps_the_library_document_byte_for_byte() {
        Python::initialize();
        let root = crate::fs_fixture::temp_root("report-catalog-guard");
        let expected = sc_compose_reports::report_catalog(&root)
            .unwrap_err()
            .to_json();
        Python::attach(|py| {
            let path = root.to_path_buf().into_pyobject(py).unwrap();
            let result = super::report_catalog(path.as_any()).unwrap();
            assert!(result.bind(py).is_instance_of::<crate::errors::PyScError>());
            let actual: String = result
                .bind(py)
                .call_method0("to_json")
                .unwrap()
                .extract()
                .unwrap();
            assert_eq!(actual, expected);
        });
    }

    #[test]
    fn report_init_returns_its_success_and_creates_the_declared_paths() {
        Python::initialize();
        let root = crate::fs_fixture::temp_root("report-init-guard");
        Python::attach(|py| {
            let path = root.to_path_buf().into_pyobject(py).unwrap();
            let result = super::reports_init(path.as_any()).unwrap();
            let result: PyRef<'_, super::PyReportsInitResult> = result.bind(py).extract().unwrap();
            let paths = result.data["created_paths"].as_array().unwrap();
            assert!(!paths.is_empty());
            for path in paths {
                let relative = path.as_str().unwrap();
                let created = root.join(relative);
                if relative.ends_with('/') {
                    assert!(created.is_dir());
                } else {
                    assert!(created.is_file());
                }
            }
        });
    }
    #[test]
    fn serialized_failure_is_err_internal() {
        struct Failure;
        impl serde::Serialize for Failure {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom(
                    "controlled report serialization failure",
                ))
            }
        }
        let failure = super::serialized(&Failure).unwrap_err();
        let crate::convert::Fail::Error(error) = &failure else {
            panic!("serialization must retain the typed library error");
        };
        assert_eq!(error.code(), sc_error::standard::ERR_INTERNAL);
        Python::initialize();
        Python::attach(|py| {
            let result = crate::errors::guard::<()>(|| Err(failure)).unwrap();
            let document = crate::wire::error_document(py, &result).unwrap();
            assert_eq!(document["code"], "ERR_INTERNAL");
            assert_eq!(
                document["cause"][0]["message"],
                "controlled report serialization failure"
            );
        });
    }
}
