use crate::wire::py_getters;
use pyo3::prelude::*;
use pyo3::types::PyString;
use sc_composer::{
    ComposeMode, ComposePolicy, ConfiningRoot, PassConfig, ResolverPolicy, VariableName,
    display_path,
};
use std::path::PathBuf;

use crate::convert::{
    arg, arg_opt, arg_or, extract_allowed_roots, extract_metadata_map, extract_pass_configs,
    extract_profile_name, extract_var_map, extract_variable_names, json_to_py,
};
use crate::enums::{parse_json_escape_mode, parse_profile_kind, parse_unknown_variable_policy};
use crate::errors::guard;

pub(crate) fn python_string_repr(py: Python<'_>, value: &str) -> PyResult<String> {
    PyString::new(py, value).repr()?.extract()
}

pub(crate) fn python_option_string_repr(py: Python<'_>, value: Option<&str>) -> PyResult<String> {
    value.map_or_else(
        || Ok("None".to_owned()),
        |value| python_string_repr(py, value),
    )
}

pub(crate) fn python_bool_repr(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

pub(crate) fn compose_mode_repr(py: Python<'_>, mode: &ComposeMode) -> PyResult<String> {
    Ok(match mode {
        ComposeMode::File { template_path } => {
            format!(
                "ComposeMode.file({:?})",
                template_path.display().to_string()
            )
        }
        ComposeMode::Profile { kind, name } => format!(
            "ComposeMode.profile(kind={}, name={})",
            python_string_repr(py, &crate::wire::enum_string(*kind))?,
            python_string_repr(py, name.as_str())?
        ),
    })
}

pub(crate) fn compose_policy_repr(py: Python<'_>, policy: &ComposePolicy) -> PyResult<String> {
    let allowed_roots = policy
        .allowed_roots
        .iter()
        .map(|root| python_string_repr(py, &display_path(root.as_path()).display().to_string()))
        .collect::<PyResult<Vec<_>>>()?
        .join(", ");
    Ok(format!(
        "ComposePolicy.create(strict_undeclared_variables={}, unknown_variable_policy={}, unbound_variable_policy={}, max_include_depth={}, allowed_roots=[{}], resolver_policy={}, passes={}, json_escape_mode={})",
        python_bool_repr(policy.strict_undeclared_variables),
        python_string_repr(
            py,
            &crate::wire::enum_string(policy.unknown_variable_policy)
        )?,
        python_option_string_repr(
            py,
            policy
                .unbound_variable_policy
                .map(crate::wire::enum_string)
                .as_deref()
        )?,
        policy.max_include_depth.get(),
        allowed_roots,
        PyResolverPolicy {
            inner: policy.resolver_policy.clone(),
        }
        .__repr__(),
        policy.passes.len(),
        policy
            .json_escape_mode
            .map_or_else(|| "None".to_owned(), crate::wire::enum_string,)
    ))
}

#[pyclass(name = "VariableName")]
#[derive(Clone, Debug)]
pub(crate) struct PyVariableName {
    pub(crate) inner: VariableName,
}

#[pymethods]
impl PyVariableName {
    #[staticmethod]
    fn create(value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            let value: String = arg("VariableName.value", value)?;
            let inner = VariableName::new(value)?;
            Ok(Self { inner })
        })
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __repr__(&self) -> String {
        format!("VariableName.create({:?})", self.inner.as_str())
    }
}

#[pyclass(name = "ProfileName")]
#[derive(Clone, Debug)]
pub(crate) struct PyProfileName {
    pub(crate) inner: sc_composer::ProfileName,
}

#[pymethods]
impl PyProfileName {
    #[staticmethod]
    pub(crate) fn create(value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            let value: String = arg("ProfileName.value", value)?;
            let inner = sc_composer::ProfileName::new(value)?;
            Ok(Self { inner })
        })
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    fn __repr__(&self) -> String {
        format!("ProfileName.create({:?})", self.inner.as_str())
    }
}

#[pyclass(name = "ConfiningRoot")]
#[derive(Clone, Debug)]
pub(crate) struct PyConfiningRoot {
    pub(crate) inner: ConfiningRoot,
}

#[pymethods]
impl PyConfiningRoot {
    #[staticmethod]
    fn create(path: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            let path: PathBuf = arg("ConfiningRoot.path", path)?;
            let inner = ConfiningRoot::new(&path)?;
            Ok(Self { inner })
        })
    }

    fn confine(&self, candidate: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            let candidate: PathBuf = arg("ConfiningRoot.confine.candidate", candidate)?;
            Ok(self.inner.confine(candidate)?.display().to_string())
        })
    }

    fn __str__(&self) -> String {
        self.inner.as_path().display().to_string()
    }
}

#[pyclass(name = "ResolverPolicy")]
#[derive(Clone, Debug)]
pub(crate) struct PyResolverPolicy {
    pub(crate) inner: ResolverPolicy,
}

#[pymethods]
impl PyResolverPolicy {
    fn __repr__(&self) -> String {
        format!(
            "ResolverPolicy(candidate_directories={}, filename_probes={})",
            self.inner.candidate_directories.len(),
            self.inner.filename_probes.len()
        )
    }
}

#[pyclass(name = "ComposeMode")]
#[derive(Clone, Debug)]
pub(crate) struct PyComposeMode {
    pub(crate) inner: ComposeMode,
}

#[pymethods]
impl PyComposeMode {
    #[staticmethod]
    fn file(template_path: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            Ok(Self {
                inner: ComposeMode::File {
                    template_path: arg("ComposeMode.file.template_path", template_path)?,
                },
            })
        })
    }

    #[staticmethod]
    fn profile(kind: &Bound<'_, PyAny>, name: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        guard(|| {
            let kind = parse_profile_kind(kind)?;
            let name = extract_profile_name(name)?;
            Ok(Self {
                inner: ComposeMode::Profile { kind, name },
            })
        })
    }

    #[getter]
    fn template_path(&self) -> Option<String> {
        match &self.inner {
            ComposeMode::File { template_path } => Some(template_path.display().to_string()),
            ComposeMode::Profile { .. } => None,
        }
    }

    #[getter]
    fn kind(&self) -> Option<String> {
        match &self.inner {
            ComposeMode::Profile { kind, .. } => Some(crate::wire::enum_string(*kind)),
            ComposeMode::File { .. } => None,
        }
    }

    #[getter]
    fn name(&self) -> Option<String> {
        match &self.inner {
            ComposeMode::Profile { name, .. } => Some(name.to_string()),
            ComposeMode::File { .. } => None,
        }
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        compose_mode_repr(py, &self.inner)
    }
}

#[pyclass(name = "ComposePolicy")]
#[derive(Clone, Debug)]
pub(crate) struct PyComposePolicy {
    pub(crate) inner: ComposePolicy,
}

py_getters! {
    PyComposePolicy {
        strict_undeclared_variables: bool => copy,
        unknown_variable_policy => enum,
        unbound_variable_policy => opt_enum,
        resolver_policy => wrap_one(PyResolverPolicy),
        passes => wrap(PyPassConfig),
        json_escape_mode => opt_enum,
    }
    extra {
        #[staticmethod]
        #[pyo3(signature = (strict_undeclared_variables=None, unknown_variable_policy=None, unbound_variable_policy=None, max_include_depth=None, allowed_roots=None, passes=None, json_escape_mode=None), text_signature = "(strict_undeclared_variables=False, unknown_variable_policy='ignore', unbound_variable_policy=None, max_include_depth=32, allowed_roots=None, passes=None, json_escape_mode=None)")]
        fn create(
            strict_undeclared_variables: Option<&Bound<'_, PyAny>>,
            unknown_variable_policy: Option<&Bound<'_, PyAny>>,
            unbound_variable_policy: Option<&Bound<'_, PyAny>>,
            max_include_depth: Option<&Bound<'_, PyAny>>,
            allowed_roots: Option<&Bound<'_, PyAny>>,
            passes: Option<&Bound<'_, PyAny>>,
            json_escape_mode: Option<&Bound<'_, PyAny>>,
        ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let strict_undeclared_variables = arg_or("ComposePolicy.strict_undeclared_variables", strict_undeclared_variables, false)?;
            let unknown_variable_policy: String = arg_or("ComposePolicy.unknown_variable_policy", unknown_variable_policy, "ignore".to_owned())?;
            let unbound_variable_policy: Option<String> = arg_opt("ComposePolicy.unbound_variable_policy", unbound_variable_policy)?;
            let max_include_depth = arg_or("ComposePolicy.max_include_depth", max_include_depth, 32_u16)?;
            let json_escape_mode: Option<String> = arg_opt("ComposePolicy.json_escape_mode", json_escape_mode)?;
            Ok(Self {
                inner: ComposePolicy {
                    strict_undeclared_variables,
                    unknown_variable_policy: parse_unknown_variable_policy(&unknown_variable_policy)?,
                    unbound_variable_policy: unbound_variable_policy
                        .as_deref().map(parse_unknown_variable_policy)
                        .transpose()?,
                    max_include_depth: sc_composer::IncludeDepth::new(max_include_depth),
                    allowed_roots: extract_allowed_roots("ComposePolicy.allowed_roots", allowed_roots)?,
                    resolver_policy: ResolverPolicy::default(),
                    passes: extract_pass_configs("ComposePolicy.passes", passes)?,
                    json_escape_mode: json_escape_mode.as_deref().map(parse_json_escape_mode).transpose()?,
                },
            })
        })
    }

        #[getter]
        fn max_include_depth(&self) -> u16 {
            self.inner.max_include_depth.get()
        }

        #[getter]
        fn allowed_roots(&self) -> Vec<String> {
            self.inner
                .allowed_roots
                .iter()
                .map(|root| root.as_path().display().to_string())
                .collect()
        }

        fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
            compose_policy_repr(py, &self.inner)
        }
    }
}

#[pyclass(name = "PassConfig")]
#[derive(Clone, Debug)]
pub(crate) struct PyPassConfig {
    pub(crate) inner: PassConfig,
}

py_getters! {
    PyPassConfig {
        pass_number: u8 => copy,
        required_variables => wrap(PyVariableName),
    }
    extra {
        #[staticmethod]
        #[pyo3(signature = (pass_number, required_variables=None, defaults=None, metadata=None))]
        fn create(
            pass_number: &Bound<'_, PyAny>,
            required_variables: Option<&Bound<'_, PyAny>>,
            defaults: Option<&Bound<'_, PyAny>>,
            metadata: Option<&Bound<'_, PyAny>>,
        ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let pass_number = arg("PassConfig.pass_number", pass_number)?;
            Ok(Self {
                inner: PassConfig {
                    pass_number: sc_composer::normalize_pass_number(pass_number),
                    required_variables: extract_variable_names(
                        "PassConfig.required_variables",
                        "convert.variable_names.item",
                        required_variables,
                    )?,
                    defaults: extract_var_map("PassConfig.defaults", defaults)?,
                    metadata: extract_metadata_map(metadata)?,
                },
            })
        })
    }

        #[getter]
        fn defaults(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
            json_to_py(py, &self.inner.defaults)
        }

        #[getter]
        fn metadata(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
            json_to_py(py, &self.inner.metadata)
        }

        fn __repr__(&self) -> String {
            format!(
                "PassConfig.create(pass_number={}, required_variables={:?}, defaults={}, metadata={})",
                self.inner.pass_number,
                self.required_variables()
                    .into_iter()
                    .map(|variable| variable.inner.to_string())
                    .collect::<Vec<_>>(),
                self.inner.defaults.len(),
                self.inner.metadata.len()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use sc_composer::{ProfileKind, ProfileName};

    use super::super::request::{PyComposeRequest, compose_request_repr};
    use super::*;
    use sc_composer::ComposeRequest;
    use std::collections::BTreeMap;

    #[test]
    fn python_repr_helpers_match_python_style_output() {
        Python::initialize();
        Python::attach(|py| {
            assert_eq!(python_string_repr(py, "claude").unwrap(), "'claude'");
            assert_eq!(
                python_option_string_repr(py, Some("claude")).unwrap(),
                "'claude'"
            );
            assert_eq!(python_option_string_repr(py, None).unwrap(), "None");
        });
        assert_eq!(python_bool_repr(true), "True");
        assert_eq!(python_bool_repr(false), "False");
    }

    #[test]
    fn compose_wrappers_emit_informative_repr_strings() {
        let mode = PyComposeMode {
            inner: ComposeMode::Profile {
                kind: ProfileKind::Agent,
                name: ProfileName::new("reviewer").unwrap(),
            },
        };
        let policy = PyComposePolicy {
            inner: ComposePolicy {
                strict_undeclared_variables: true,
                ..ComposePolicy::default()
            },
        };
        let request = PyComposeRequest {
            inner: ComposeRequest {
                runtime: Some(sc_composer::RuntimeKind::Claude),
                mode: mode.inner.clone(),
                root: ConfiningRoot::new(std::env::temp_dir()).unwrap(),
                vars_input: BTreeMap::from([(
                    VariableName::new("name").unwrap(),
                    serde_json::json!("world"),
                )]),
                vars_env: BTreeMap::new(),
                vars_defaults: BTreeMap::new(),
                guidance_block: Some("use the guide".to_owned()),
                user_prompt: Some("render this".to_owned()),
                policy: policy.inner.clone(),
            },
        };

        Python::initialize();
        Python::attach(|py| {
            assert_eq!(
                mode.__repr__(py).unwrap(),
                "ComposeMode.profile(kind='agent', name='reviewer')"
            );
            assert!(
                policy
                    .__repr__(py)
                    .unwrap()
                    .contains("unknown_variable_policy='ignore'")
            );
            assert!(
                compose_request_repr(py, &request.inner)
                    .unwrap()
                    .contains("runtime='claude'")
            );
            assert!(
                compose_request_repr(py, &request.inner)
                    .unwrap()
                    .contains("guidance_block=True")
            );
            assert!(
                compose_request_repr(py, &request.inner)
                    .unwrap()
                    .contains("user_prompt=True")
            );
        });
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::*;

    #[test]
    fn name_factories_keep_library_error_documents() {
        Python::initialize();
        Python::attach(|py| {
            let empty = PyString::new(py, "");
            let actual = PyVariableName::create(empty.as_any()).unwrap();
            let expected: serde_json::Value =
                serde_json::from_str(&VariableName::new("").unwrap_err().to_json()).unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
            let actual = PyProfileName::create(empty.as_any()).unwrap();
            let expected: serde_json::Value =
                serde_json::from_str(&sc_composer::ProfileName::new("").unwrap_err().to_json())
                    .unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
            let valid = PyString::new(py, "valid");
            let value = PyVariableName::create(valid.as_any()).unwrap();
            assert!(value.bind(py).is_instance_of::<PyVariableName>());
        });
    }

    #[test]
    fn root_and_mode_errors_keep_their_context() {
        let fixture = crate::fs_fixture::temp_root("type-outcomes");
        let missing = fixture.join("missing");
        Python::initialize();
        Python::attach(|py| {
            let path = PyString::new(py, missing.to_str().unwrap());
            let actual = PyConfiningRoot::create(path.as_any()).unwrap();
            let expected: serde_json::Value =
                serde_json::from_str(&ConfiningRoot::new(&missing).unwrap_err().to_json()).unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
            let root = PyConfiningRoot {
                inner: ConfiningRoot::new(fixture.as_ref() as &std::path::Path).unwrap(),
            };
            let actual = root.confine(path.as_any()).unwrap();
            let expected: serde_json::Value =
                serde_json::from_str(&root.inner.confine(&missing).unwrap_err().to_json()).unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
            let bad = 1_i32.into_pyobject(py).unwrap().into_any();
            let actual = PyComposeMode::file(&bad).unwrap();
            assert_eq!(
                crate::wire::error_document(py, &actual).unwrap()["code"],
                "ERR_ARGUMENT"
            );
            let bogus = PyString::new(py, "bogus");
            let name = PyString::new(py, "name");
            let actual = PyComposeMode::profile(bogus.as_any(), name.as_any()).unwrap();
            let expected: serde_json::Value = serde_json::from_str(
                &sc_composer::parse_enum("profile kind", "bogus", sc_composer::ProfileKind::ALL)
                    .unwrap_err()
                    .to_json(),
            )
            .unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
            let kind = PyString::new(py, "agent");
            let name = PyString::new(py, "");
            let actual = PyComposeMode::profile(kind.as_any(), name.as_any()).unwrap();
            let expected: serde_json::Value =
                serde_json::from_str(&sc_composer::ProfileName::new("").unwrap_err().to_json())
                    .unwrap();
            assert_eq!(crate::wire::error_document(py, &actual).unwrap(), expected);
        });
    }
    #[test]
    fn policy_and_pass_creators_return_argument_errors() {
        Python::initialize();
        Python::attach(|py| {
            let bogus = PyString::new(py, "bogus");
            let result =
                PyComposePolicy::create(None, Some(bogus.as_any()), None, None, None, None, None)
                    .unwrap();
            let expected: serde_json::Value = serde_json::from_str(
                &sc_composer::parse_enum(
                    "unknown-variable policy",
                    "bogus",
                    sc_composer::UnknownVariablePolicy::ALL,
                )
                .unwrap_err()
                .to_json(),
            )
            .unwrap();
            assert_eq!(crate::wire::error_document(py, &result).unwrap(), expected);
            let result = PyPassConfig::create(bogus.as_any(), None, None, None).unwrap();
            assert_eq!(
                crate::wire::error_document(py, &result).unwrap()["code"],
                "ERR_ARGUMENT"
            );
        });
    }
}
