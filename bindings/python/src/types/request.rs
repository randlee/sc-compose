use crate::wire::py_getters;
use pyo3::prelude::*;
use sc_composer::{
    ComposePolicy, ComposeRequest, ConfiningRoot, LoadedTemplateRequest, NamedTemplateAsset,
};
use std::path::PathBuf;

use super::policy::{
    PyComposeMode, PyComposePolicy, compose_mode_repr, compose_policy_repr, python_bool_repr,
    python_option_string_repr,
};
use crate::convert::{
    arg, arg_opt, extract_string_map, extract_supporting_templates, extract_var_map,
};

use crate::errors::guard;

#[pyclass(name = "ComposeRequest")]
#[derive(Clone, Debug)]
pub(crate) struct PyComposeRequest {
    pub(crate) inner: ComposeRequest,
}

pub(crate) fn compose_request_repr(py: Python<'_>, request: &ComposeRequest) -> PyResult<String> {
    Ok(format!(
        "ComposeRequest.create(root={:?}, mode={}, runtime={}, vars_input={}, vars_env={}, vars_defaults={}, guidance_block={}, user_prompt={}, policy={})",
        request.root.as_path().display().to_string(),
        compose_mode_repr(py, &request.mode)?,
        python_option_string_repr(py, request.runtime.map(crate::wire::enum_string).as_deref())?,
        request.vars_input.len(),
        request.vars_env.len(),
        request.vars_defaults.len(),
        python_bool_repr(request.guidance_block.is_some()),
        python_bool_repr(request.user_prompt.is_some()),
        compose_policy_repr(py, &request.policy)?
    ))
}

py_getters! {
    PyComposeRequest {
        runtime => opt_enum,
        mode => wrap_one(PyComposeMode),
        policy => wrap_one(PyComposePolicy),
    }
    extra {
        #[staticmethod]
        #[pyo3(signature = (root, mode, vars_input=None, vars_env=None, vars_defaults=None, guidance_block=None, user_prompt=None, policy=None, runtime=None))]
        #[allow(
            clippy::too_many_arguments,
            reason = "Python constructor shape is part of the planned public API and PyO3 extracts owned PyRef arguments."
        )]
        fn create(
            root: &Bound<'_, PyAny>,
            mode: &Bound<'_, PyAny>,
            vars_input: Option<&Bound<'_, PyAny>>,
            vars_env: Option<&Bound<'_, PyAny>>,
            vars_defaults: Option<&Bound<'_, PyAny>>,
            guidance_block: Option<&Bound<'_, PyAny>>,
            user_prompt: Option<&Bound<'_, PyAny>>,
            policy: Option<&Bound<'_, PyAny>>,
            runtime: Option<&Bound<'_, PyAny>>,
        ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let mode: PyRef<'_, PyComposeMode> = arg("ComposeRequest.mode", mode)?;
            let guidance_block: Option<String> = arg_opt("ComposeRequest.guidance_block", guidance_block)?;
            let user_prompt: Option<String> = arg_opt("ComposeRequest.user_prompt", user_prompt)?;
            let policy: Option<PyRef<'_, PyComposePolicy>> = arg_opt("ComposeRequest.policy", policy)?;
            let root_string: PathBuf = arg("ComposeRequest.root", root)?;
            let root_path = ConfiningRoot::new(&root_string)?;
            let mut effective_policy = policy
                .as_ref()
                .map_or_else(ComposePolicy::default, |policy| policy.inner.clone());
            crate::config::apply_config(root.py(), &root_path, &mut effective_policy)?;
            Ok(Self {
                inner: ComposeRequest {
                    runtime: runtime.map(crate::enums::parse_runtime_kind).transpose()?,
                    mode: mode.inner.clone(),
                    root: root_path,
                    vars_input: extract_var_map("ComposeRequest.vars_input", vars_input)?,
                    vars_env: extract_var_map("ComposeRequest.vars_env", vars_env)?,
                    vars_defaults: extract_var_map("ComposeRequest.vars_defaults", vars_defaults)?,
                    guidance_block,
                    user_prompt,
                    policy: effective_policy,
                },
            })
        })
    }

        #[getter]
        fn root(&self) -> String {
            self.inner.root.as_path().display().to_string()
        }

        fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
            compose_request_repr(py, &self.inner)
        }
    }
}

#[pyclass(name = "NamedTemplateAsset")]
#[derive(Clone, Debug)]
pub(crate) struct PyNamedTemplateAsset {
    pub(crate) inner: NamedTemplateAsset,
}

py_getters! {
    PyNamedTemplateAsset {
        template_name: String => clone,
        template_text: String => clone,
    }
    extra {
        #[staticmethod]
        fn create(template_name: &Bound<'_, PyAny>, template_text: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            let template_name = arg("NamedTemplateAsset.template_name", template_name)?;
            let template_text = arg("NamedTemplateAsset.template_text", template_text)?;
            Ok(Self {
                inner: NamedTemplateAsset {
                    template_name,
                    template_text,
                },
            })
        })
    }
    }
}

#[pyclass(name = "LoadedTemplateRequest")]
#[derive(Clone, Debug)]
pub(crate) struct PyLoadedTemplateRequest {
    pub(crate) inner: LoadedTemplateRequest,
}

#[pymethods]
impl PyLoadedTemplateRequest {
    #[staticmethod]
    #[pyo3(signature = (template_name, template_text, context, supporting_templates=None))]
    fn create(
        template_name: &Bound<'_, PyAny>,
        template_text: &Bound<'_, PyAny>,
        context: &Bound<'_, PyAny>,
        supporting_templates: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let template_name = arg("LoadedTemplateRequest.template_name", template_name)?;
            let template_text = arg("LoadedTemplateRequest.template_text", template_text)?;
            Ok(Self {
                inner: LoadedTemplateRequest {
                    template_name,
                    template_text,
                    context: extract_string_map(context)?,
                    supporting_templates: extract_supporting_templates(
                        "LoadedTemplateRequest.supporting_templates",
                        supporting_templates,
                    )?,
                },
            })
        })
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::*;
    use pyo3::types::PyString;

    #[test]
    fn asset_factories_return_argument_documents() {
        Python::initialize();
        Python::attach(|py| {
            let bad = 1_i32.into_pyobject(py).unwrap().into_any();
            let text = PyString::new(py, "text");
            let named = PyNamedTemplateAsset::create(&bad, text.as_any()).unwrap();
            let doc = crate::wire::error_document(py, &named).unwrap();
            assert_eq!(doc["code"], "ERR_ARGUMENT");
            assert_eq!(doc["details"]["argument"]["name"], "template_name");
            let loaded = PyLoadedTemplateRequest::create(&bad, text.as_any(), &bad, None).unwrap();
            let doc = crate::wire::error_document(py, &loaded).unwrap();
            assert_eq!(doc["code"], "ERR_ARGUMENT");
            assert_eq!(doc["details"]["argument"]["name"], "template_name");
        });
    }

    #[test]
    fn request_factory_keeps_missing_root_error_and_returns_valid_request() {
        let fixture = crate::fs_fixture::temp_root("request-outcomes");
        let missing = fixture.join("missing");
        Python::initialize();
        Python::attach(|py| {
            let path = PyString::new(py, missing.to_str().unwrap());
            let mode = Py::new(
                py,
                PyComposeMode {
                    inner: sc_composer::ComposeMode::File {
                        template_path: "x.j2".into(),
                    },
                },
            )
            .unwrap();
            let actual = PyComposeRequest::create(
                path.as_any(),
                mode.bind(py).as_any(),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let expected: serde_json::Value = serde_json::from_str(
                &sc_composer::ConfiningRoot::new(&missing)
                    .unwrap_err()
                    .to_json(),
            )
            .unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
            let root = PyString::new(py, fixture.to_str().unwrap());
            let actual = PyComposeRequest::create(
                root.as_any(),
                mode.bind(py).as_any(),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            assert!(actual.bind(py).is_instance_of::<PyComposeRequest>());
        });
    }
}
