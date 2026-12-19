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
use crate::convert::{extract_string_map, extract_supporting_templates, extract_var_map};
use crate::errors::parse_error;

#[pyclass(name = "ComposeRequest")]
#[derive(Clone, Debug)]
pub(crate) struct PyComposeRequest {
    pub(crate) inner: ComposeRequest,
    pub(crate) root_report: Vec<String>,
}

pub(crate) fn compose_request_repr(py: Python<'_>, request: &ComposeRequest) -> PyResult<String> {
    Ok(format!(
        "ComposeRequest(root={:?}, mode={}, runtime={}, vars_input={}, vars_env={}, vars_defaults={}, guidance_block={}, user_prompt={}, policy={})",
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
        #[new]
        #[pyo3(signature = (root, mode, vars_input=None, vars_env=None, vars_defaults=None, guidance_block=None, user_prompt=None, policy=None, runtime=None))]
        #[allow(
            clippy::too_many_arguments,
            reason = "Python constructor shape is part of the planned public API and PyO3 extracts owned PyRef arguments."
        )]
        fn new(
            root: &Bound<'_, PyAny>,
            mode: PyRef<'_, PyComposeMode>,
            vars_input: Option<&Bound<'_, PyAny>>,
            vars_env: Option<&Bound<'_, PyAny>>,
            vars_defaults: Option<&Bound<'_, PyAny>>,
            guidance_block: Option<String>,
            user_prompt: Option<String>,
            policy: Option<PyRef<'_, PyComposePolicy>>,
            runtime: Option<&Bound<'_, PyAny>>,
        ) -> PyResult<Self> {
            let root_string = root.extract::<PathBuf>()?;
            let root_path = ConfiningRoot::new(&root_string).map_err(parse_error)?;
            let mut effective_policy = policy
                .as_ref()
                .map_or_else(ComposePolicy::default, |policy| policy.inner.clone());
            let root_report =
                crate::config::apply_config(root.py(), &root_path, &mut effective_policy)?;
            Ok(Self {
                root_report,
                inner: ComposeRequest {
                    runtime: runtime.map(crate::enums::parse_runtime_kind).transpose()?,
                    mode: mode.inner.clone(),
                    root: root_path,
                    vars_input: extract_var_map(vars_input)?,
                    vars_env: extract_var_map(vars_env)?,
                    vars_defaults: extract_var_map(vars_defaults)?,
                    guidance_block,
                    user_prompt,
                    policy: effective_policy,
                },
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
        #[new]
        fn new(template_name: String, template_text: String) -> Self {
            Self {
                inner: NamedTemplateAsset {
                    template_name,
                    template_text,
                },
            }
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
    #[new]
    #[pyo3(signature = (template_name, template_text, context, supporting_templates=None))]
    fn new(
        template_name: String,
        template_text: String,
        context: &Bound<'_, PyAny>,
        supporting_templates: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: LoadedTemplateRequest {
                template_name,
                template_text,
                context: extract_string_map(context)?,
                supporting_templates: extract_supporting_templates(supporting_templates)?,
            },
        })
    }
}
