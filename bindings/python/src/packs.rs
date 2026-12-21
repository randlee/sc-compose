//! Python adapters for the pack library; configuration stays at this boundary.

use crate::wire::py_getters;
use std::path::PathBuf;

use pyo3::prelude::*;
use sc_compose_packs::{Example, StoreKind, TemplateStore, load_examples};
use sc_composer::to_forward_slash;

use crate::convert::{Fail, arg, arg_opt, json_to_py};
use crate::errors::outcome_fns;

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

py_getters! {
    PyTemplatePack {
        root => fwd_path,
        template_path => fwd_path,
    }
    extra {
        #[getter]
        fn input_defaults(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
            json_to_py(py, &self.inner.input_defaults)
        }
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
    explicit: Option<PathBuf>,
    kind: StoreKind,
) -> Result<TemplateStore, Fail> {
    let cwd = std::env::current_dir()
        .map_err(|source| sc_error::Error::io(std::path::Path::new("."), source))?;
    let mut context = sc_compose_config::LoadContext::from_process(cwd.clone())
        .map_err(|source| sc_error::Error::io(&cwd, source))?;
    if let Some(path) = explicit {
        let key = match kind {
            StoreKind::Examples => sc_compose_config::DATA_DIR_ENV,
            StoreKind::Templates => sc_compose_config::TEMPLATE_DIR_ENV,
        };
        context.environment.retain(|(name, _)| name != key);
        context
            .environment
            .push((key.into(), path.into_os_string()));
    }
    let settings = sc_compose_config::load(&context);
    crate::config::warn_all(py, &settings.warnings)?;
    Ok(TemplateStore::from_settings(&settings, kind)?)
}

outcome_fns! {
    #[pyfunction]
    #[pyo3(signature = (*, data_dir=None))]
    fn list_examples(py: Python<'_>, data_dir: Option<&Bound<'_, PyAny>>) -> Vec<PyExample> {
        let data_dir: Option<PathBuf> = arg_opt("list_examples.data_dir", data_dir)?;
        let examples = load_examples(&store(py, data_dir, StoreKind::Examples)?)?;
        Ok(examples.into_iter().map(PyExample::from).collect())
    }

    #[pyfunction]
    #[pyo3(signature = (name, *, data_dir=None))]
    fn suggest_example(
        py: Python<'_>,
        name: &Bound<'_, PyAny>,
        data_dir: Option<&Bound<'_, PyAny>>,
    ) -> Option<String> {
        let name: String = arg("suggest_example.name", name)?;
        let data_dir: Option<PathBuf> = arg_opt("suggest_example.data_dir", data_dir)?;
        Ok(sc_compose_packs::suggest(&store(py, data_dir, StoreKind::Examples)?, &name)?)
    }

    #[pyfunction]
    #[pyo3(signature = (name, *, data_dir=None))]
    fn get_example(
        py: Python<'_>,
        name: &Bound<'_, PyAny>,
        data_dir: Option<&Bound<'_, PyAny>>,
    ) -> Option<PyTemplatePack> {
        let name: String = arg("get_example.name", name)?;
        let data_dir: Option<PathBuf> = arg_opt("get_example.data_dir", data_dir)?;
        let pack = store(py, data_dir, StoreKind::Examples)?.get_example(&name)?;
        Ok(pack.map(|inner| PyTemplatePack { inner }))
    }

    #[pyfunction]
    #[pyo3(signature = (*, templates_dir=None))]
    fn list_templates(py: Python<'_>, templates_dir: Option<&Bound<'_, PyAny>>) -> Vec<PyTemplateMeta> {
        let templates_dir: Option<PathBuf> = arg_opt("list_templates.templates_dir", templates_dir)?;
        Ok(store(py, templates_dir, StoreKind::Templates)?
            .list()?
            .into_iter()
            .map(PyTemplateMeta::from)
            .collect())
    }

    #[pyfunction]
    #[pyo3(signature = (name, *, templates_dir=None))]
    fn get_template(
        py: Python<'_>,
        name: &Bound<'_, PyAny>,
        templates_dir: Option<&Bound<'_, PyAny>>,
    ) -> Option<PyTemplatePack> {
        let name: String = arg("get_template.name", name)?;
        let templates_dir: Option<PathBuf> = arg_opt("get_template.templates_dir", templates_dir)?;
        let pack = store(py, templates_dir, StoreKind::Templates)?.get_template(&name)?;
        Ok(pack.map(|inner| PyTemplatePack { inner }))
    }

    #[pyfunction]
    #[pyo3(signature = (source, *, name=None, templates_dir=None))]
    fn add_template(
        py: Python<'_>,
        source: &Bound<'_, PyAny>,
        name: Option<&Bound<'_, PyAny>>,
        templates_dir: Option<&Bound<'_, PyAny>>,
    ) -> PyTemplateAddResult {
        let name: Option<String> = arg_opt("add_template.name", name)?;
        let templates_dir: Option<PathBuf> = arg_opt("add_template.templates_dir", templates_dir)?;
        let source: PathBuf = arg("add_template.source", source)?;
        let value = store(py, templates_dir, StoreKind::Templates)?.add(&source, name.as_deref())?;
        Ok(PyTemplateAddResult {
            name: value.name,
            source: to_forward_slash(&value.source),
            destination: to_forward_slash(&value.destination),
            changed: value.changed,
        })
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::PyScError;
    use pyo3::types::{PyDict, PyInt};
    use serde_json::{Value, json};

    fn module(py: Python<'_>) -> Bound<'_, PyModule> {
        let module = PyModule::new(py, "pack_outcome_tests").unwrap();
        module.add_class::<PyScError>().unwrap();
        register(&module).unwrap();
        module
    }

    fn call<'py>(
        module: &Bound<'py, PyModule>,
        name: &str,
        kwargs: &Bound<'py, PyDict>,
    ) -> Bound<'py, PyAny> {
        module
            .getattr(name)
            .unwrap()
            .call((), Some(kwargs))
            .unwrap()
    }

    fn assert_error(py: Python<'_>, value: &Bound<'_, PyAny>, expected: &sc_error::Error) -> Value {
        assert!(value.is_instance_of::<PyScError>());
        let actual: String = value.call_method0("to_json").unwrap().extract().unwrap();
        assert_eq!(actual, expected.to_json());
        let document: Value = serde_json::from_str(&actual).unwrap();
        for (getter, key) in [
            ("code", "code"),
            ("class_name", "class"),
            ("severity", "severity"),
            ("message", "message"),
            ("details", "details"),
            ("hints", "hints"),
            ("cause", "cause"),
        ] {
            let actual: String = py
                .import("json")
                .unwrap()
                .call_method1("dumps", (value.getattr(getter).unwrap(),))
                .unwrap()
                .extract()
                .unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&actual).unwrap(),
                document[key]
            );
        }
        document
    }

    #[test]
    fn registered_pack_functions_return_complete_argument_errors() {
        Python::initialize();
        Python::attach(|py| {
            let module = module(py);
            let wrong = PyInt::new(py, 42);
            for (function, parameter, id, expected_text) in [
                (
                    "list_examples",
                    "data_dir",
                    "list_examples.data_dir",
                    "a path or None",
                ),
                ("suggest_example", "name", "suggest_example.name", "a str"),
                ("get_example", "name", "get_example.name", "a str"),
                (
                    "list_templates",
                    "templates_dir",
                    "list_templates.templates_dir",
                    "a path or None",
                ),
                ("get_template", "name", "get_template.name", "a str"),
                ("add_template", "source", "add_template.source", "a path"),
            ] {
                let kwargs = PyDict::new(py);
                kwargs.set_item(parameter, &wrong).unwrap();
                let expected = if parameter == "name" {
                    arg::<String>(id, wrong.as_any()).unwrap_err()
                } else {
                    arg::<PathBuf>(id, wrong.as_any()).unwrap_err()
                };
                let Fail::Error(expected) = expected else {
                    panic!("ordinary conversion failure must be a native error")
                };
                let result = call(&module, function, &kwargs);
                let document = assert_error(py, &result, &expected);
                assert_eq!(document["code"], "ERR_ARGUMENT", "{function}");
                assert_eq!(document["class"], "ARGUMENT", "{function}");
                assert_eq!(
                    document["details"]["argument"],
                    json!({
                        "name": parameter, "expected": expected_text, "given": "int"
                    }),
                    "{function}"
                );
                assert!(!document["hints"].as_array().unwrap().is_empty());
                assert!(!document["cause"].as_array().unwrap().is_empty());
            }
        });
    }

    #[test]
    fn registered_get_template_preserves_the_native_parse_error_and_cause() {
        let root = tempfile::tempdir().unwrap();
        let broken = root.path().join("broken");
        std::fs::create_dir(&broken).unwrap();
        std::fs::write(broken.join("template.json"), "{").unwrap();
        let expected = TemplateStore::templates(root.path().to_path_buf())
            .get_template("broken")
            .unwrap_err();
        Python::initialize();
        Python::attach(|py| {
            let module = module(py);
            let kwargs = PyDict::new(py);
            kwargs.set_item("name", "broken").unwrap();
            kwargs
                .set_item("templates_dir", root.path().to_str().unwrap())
                .unwrap();
            let result = call(&module, "get_template", &kwargs);
            let document = assert_error(py, &result, &expected);
            assert_eq!(document["code"], "ERR_CONFIG_PARSE");
            assert!(!document["cause"].as_array().unwrap().is_empty());
        });
    }

    #[test]
    fn registered_pack_successes_keep_values_and_real_imported_files() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let examples = data.join("examples");
        std::fs::create_dir_all(&examples).unwrap();
        std::fs::write(examples.join("hello.j2"), "Hello").unwrap();
        let source = root.path().join("source.j2");
        std::fs::write(&source, "Hello from import").unwrap();
        let templates = root.path().join("templates");
        Python::initialize();
        Python::attach(|py| {
            let module = module(py);
            let kwargs = PyDict::new(py);
            kwargs.set_item("data_dir", data.to_str().unwrap()).unwrap();
            let listed = call(&module, "list_examples", &kwargs);
            assert_eq!(listed.len().unwrap(), 1);
            assert_eq!(
                listed
                    .get_item(0)
                    .unwrap()
                    .getattr("name")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "hello"
            );
            kwargs.set_item("name", "helo").unwrap();
            assert_eq!(
                call(&module, "suggest_example", &kwargs)
                    .extract::<String>()
                    .unwrap(),
                "hello"
            );
            kwargs.set_item("name", "hello").unwrap();
            let loaded = call(&module, "get_example", &kwargs);
            assert_eq!(
                loaded.getattr("root").unwrap().extract::<String>().unwrap(),
                to_forward_slash(&examples)
            );
            assert_eq!(
                loaded
                    .getattr("template_path")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "hello.j2"
            );

            let kwargs = PyDict::new(py);
            kwargs.set_item("source", source.to_str().unwrap()).unwrap();
            kwargs.set_item("name", "hello").unwrap();
            kwargs
                .set_item("templates_dir", templates.to_str().unwrap())
                .unwrap();
            let added = call(&module, "add_template", &kwargs);
            assert!(added.getattr("changed").unwrap().extract::<bool>().unwrap());
            let destination = templates.join("hello");
            assert_eq!(
                added
                    .getattr("destination")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                to_forward_slash(&destination)
            );
            assert_eq!(
                std::fs::read_to_string(destination.join("source.j2")).unwrap(),
                "Hello from import"
            );
            kwargs.del_item("source").unwrap();
            let loaded = call(&module, "get_template", &kwargs);
            assert_eq!(
                loaded.getattr("root").unwrap().extract::<String>().unwrap(),
                to_forward_slash(&destination)
            );
            assert_eq!(
                loaded
                    .getattr("template_path")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "source.j2"
            );
            kwargs.del_item("name").unwrap();
            let listed = call(&module, "list_templates", &kwargs);
            assert_eq!(listed.len().unwrap(), 1);
            assert_eq!(
                listed
                    .get_item(0)
                    .unwrap()
                    .getattr("name")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "hello"
            );
        });
    }
}
