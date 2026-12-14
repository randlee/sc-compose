//! Python adapters for the pack library; configuration stays at this boundary.

use std::path::PathBuf;

use pyo3::prelude::*;
use sc_compose_packs::{Example, GetTemplateError, PackError, TemplateStore, load_examples};
use sc_composer::{RecoveryHintKind, to_forward_slash};

use crate::convert::{coerce_path_like, json_to_py};
use crate::errors::{config_error, config_error_with_recovery_hints};

#[pyclass(name = "TemplateMeta", frozen, get_all)]
struct PyTemplateMeta {
    name: String,
    path: String,
    description: Option<String>,
    version: Option<String>,
}

#[pyclass(name = "Example", frozen, get_all)]
struct PyExample {
    name: String,
    path: String,
    description: Option<String>,
    version: Option<String>,
    required_variables: Option<Vec<String>>,
    sample_vars: Option<String>,
}

impl From<Example> for PyExample {
    fn from(value: Example) -> Self {
        let meta = value.meta;
        Self {
            name: meta.name,
            path: to_forward_slash(&meta.path),
            description: meta.description,
            version: meta.version,
            required_variables: value.required_variables,
            sample_vars: value.sample_vars.as_deref().map(to_forward_slash),
        }
    }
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
    for warning in &settings.warnings {
        py.import("warnings")?
            .call_method1("warn", (format!("{}: {warning}", warning.code()),))?;
    }
    let root = if examples {
        settings.examples_dir()
    } else {
        settings.templates_dir.map(|root| root.value)
    };
    let root = root.ok_or_else(|| pack_error("pack directory is unavailable".to_owned()))?;
    Ok(if examples {
        TemplateStore::examples(root)
    } else {
        TemplateStore::templates(root)
    })
}

fn pack_error(message: String) -> PyErr {
    config_error(message, Some("ERR_CONFIG_PARSE"))
}

fn classified_pack_error(error: &PackError) -> PyErr {
    let message = match std::error::Error::source(error) {
        Some(source) => format!("{error}: {source}"),
        None => error.to_string(),
    };
    let hints = error
        .recovery_hints()
        .into_iter()
        .map(|hint| match hint.kind {
            RecoveryHintKind::InspectPath { path } => {
                format!("inspect {}", to_forward_slash(&path))
            }
            RecoveryHintKind::ReviewConfiguration { key } => key,
            other => format!("{other:?}"),
        })
        .collect();
    config_error_with_recovery_hints(message, Some(error.code().as_str()), hints)
}

#[pyfunction]
#[pyo3(signature = (*, data_dir=None))]
fn list_examples(py: Python<'_>, data_dir: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<PyExample>> {
    load_examples(&store(py, data_dir, true)?)
        .map(|items| items.into_iter().map(PyExample::from).collect())
        .map_err(|error| classified_pack_error(&error))
}

#[pyfunction]
#[pyo3(signature = (name, *, data_dir=None))]
fn suggest_example(
    py: Python<'_>,
    name: &str,
    data_dir: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<String>> {
    sc_compose_packs::suggest(&store(py, data_dir, true)?, name)
        .map_err(|error| classified_pack_error(&error))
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
        .map_err(|error| classified_pack_error(&error))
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
        .map_err(|error| classified_pack_error(&error))
}

#[pyfunction]
#[pyo3(signature = (name, *, templates_dir=None))]
fn get_template(
    py: Python<'_>,
    name: &str,
    templates_dir: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<PyTemplatePack>> {
    store(py, templates_dir, false)?
        .get_template(name)
        .map(|pack| pack.map(|inner| PyTemplatePack { inner }))
        .map_err(|error| match error {
            GetTemplateError::Parse(error) | GetTemplateError::NotRenderable(error) => {
                classified_pack_error(&error)
            }
        })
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
        .map_err(|error| classified_pack_error(&error.into_pack_error()))?;
    Ok(PyTemplateAddResult {
        name: value.name,
        source: to_forward_slash(&value.source),
        destination: to_forward_slash(&value.destination),
        changed: value.changed,
    })
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyTemplateMeta>()?;
    module.add_class::<PyExample>()?;
    module.add_class::<PyTemplatePack>()?;
    module.add_class::<PyTemplateAddResult>()?;
    module.add_function(wrap_pyfunction!(list_examples, module)?)?;
    module.add_function(wrap_pyfunction!(suggest_example, module)?)?;
    module.add_function(wrap_pyfunction!(get_example, module)?)?;
    module.add_function(wrap_pyfunction!(list_templates, module)?)?;
    module.add_function(wrap_pyfunction!(get_template, module)?)?;
    module.add_function(wrap_pyfunction!(add_template, module)?)?;
    Ok(())
}
