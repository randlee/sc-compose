//! Python adapters for the pack library; configuration stays at this boundary.

use std::path::PathBuf;

use pyo3::prelude::*;
use sc_compose_packs::{AddError, TemplateStore};
use sc_composer::to_forward_slash;

use crate::convert::{coerce_path_like, json_to_py};
use crate::errors::{config_error, config_error_with_recovery_hints};

#[pyclass(name = "TemplateMeta", frozen, get_all)]
struct PyTemplateMeta {
    name: String,
    path: String,
    description: Option<String>,
    version: Option<String>,
}

impl From<sc_compose_packs::TemplateMeta> for PyTemplateMeta {
    fn from(value: sc_compose_packs::TemplateMeta) -> Self {
        Self {
            name: value.name,
            path: to_forward_slash(&value.path),
            description: value.description,
            version: value.version,
        }
    }
}

#[pyclass(name = "TemplatePack", frozen)]
struct PyTemplatePack {
    inner: sc_compose_packs::TemplatePack,
}

#[pymethods]
impl PyTemplatePack {
    #[getter]
    fn root(&self) -> String {
        to_forward_slash(&self.inner.root)
    }
    #[getter]
    fn template_path(&self) -> String {
        to_forward_slash(&self.inner.template_path)
    }
    #[getter]
    fn input_defaults(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &self.inner.input_defaults)
    }
}

#[pyclass(name = "TemplateAddResult", frozen, get_all)]
struct PyTemplateAddResult {
    name: String,
    source: String,
    destination: String,
    changed: bool,
}

fn store(
    py: Python<'_>,
    explicit: Option<&Bound<'_, PyAny>>,
    examples: bool,
) -> PyResult<TemplateStore> {
    let cwd = std::env::current_dir().map_err(|error| pack_error(error.to_string()))?;
    let mut context = sc_compose_config::LoadContext::from_process(cwd);
    if let Some(path) = explicit {
        let key = if examples {
            sc_compose_config::DATA_DIR_ENV
        } else {
            sc_compose_config::TEMPLATE_DIR_ENV
        };
        context.environment.retain(|(name, _)| name != key);
        context
            .environment
            .push((key.into(), coerce_path_like(path)?.into()));
    }
    let settings = sc_compose_config::load(&context);
    for warning in settings.warnings {
        py.import("warnings")?
            .call_method1("warn", (format!("{}: {warning:?}", warning.code()),))?;
    }
    let root = if examples {
        settings.data_dir
    } else {
        settings.templates_dir
    };
    let root = root
        .ok_or_else(|| pack_error("pack directory is unavailable".to_owned()))?
        .value;
    Ok(if examples {
        TemplateStore::examples(root.join("examples"))
    } else {
        TemplateStore::templates(root)
    })
}

fn pack_error(message: String) -> PyErr {
    config_error(message, Some("ERR_CONFIG_PARSE"))
}

#[pyfunction]
#[pyo3(signature = (*, data_dir=None))]
fn list_examples(
    py: Python<'_>,
    data_dir: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<PyTemplateMeta>> {
    store(py, data_dir, true)?
        .list()
        .map(|items| items.into_iter().map(PyTemplateMeta::from).collect())
        .map_err(|error| {
            config_error_with_recovery_hints(
                error.to_string(),
                Some("ERR_CONFIG_PACK_NOT_RENDERABLE"),
                vec!["add a .j2 file to the template pack directory".to_owned()],
            )
        })
}

#[pyfunction]
#[pyo3(signature = (name, *, data_dir=None))]
fn get_example(
    py: Python<'_>,
    name: &str,
    data_dir: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<PyTemplatePack>> {
    store(py, data_dir, true)?
        .get_example(name)
        .map(|pack| pack.map(|inner| PyTemplatePack { inner }))
        .map_err(|error| {
            config_error_with_recovery_hints(
                error.to_string(),
                Some("ERR_CONFIG_PACK_NOT_RENDERABLE"),
                vec!["add a .j2 file to the template pack directory".to_owned()],
            )
        })
}

#[pyfunction]
#[pyo3(signature = (*, templates_dir=None))]
fn list_templates(
    py: Python<'_>,
    templates_dir: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<PyTemplateMeta>> {
    store(py, templates_dir, false)?
        .list()
        .map(|items| items.into_iter().map(PyTemplateMeta::from).collect())
        .map_err(|error| pack_error(error.to_string()))
}

#[pyfunction]
#[pyo3(signature = (source, *, name=None, templates_dir=None))]
fn add_template(
    py: Python<'_>,
    source: &Bound<'_, PyAny>,
    name: Option<&str>,
    templates_dir: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyTemplateAddResult> {
    let source = PathBuf::from(coerce_path_like(source)?);
    let value = store(py, templates_dir, false)?
        .add(&source, name)
        .map_err(|error| match error {
            AddError::AlreadyExists { destination } => config_error_with_recovery_hints(
                format!("template pack already exists at {}", destination.display()),
                Some("ERR_CONFIG_TEMPLATE_EXISTS"),
                vec![
                    format!("inspect {}", to_forward_slash(&destination)),
                    "delete the existing template or use a different name".to_owned(),
                ],
            ),
            AddError::Other(error) => pack_error(error.to_string()),
        })?;
    Ok(PyTemplateAddResult {
        name: value.name,
        source: to_forward_slash(&value.source),
        destination: to_forward_slash(&value.destination),
        changed: value.changed,
    })
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyTemplateMeta>()?;
    module.add_class::<PyTemplatePack>()?;
    module.add_class::<PyTemplateAddResult>()?;
    module.add_function(wrap_pyfunction!(list_examples, module)?)?;
    module.add_function(wrap_pyfunction!(get_example, module)?)?;
    module.add_function(wrap_pyfunction!(list_templates, module)?)?;
    module.add_function(wrap_pyfunction!(add_template, module)?)?;
    Ok(())
}
