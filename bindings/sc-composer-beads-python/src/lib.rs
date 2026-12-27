//! Typed Python adapter for the versioned `sc-composer-beads` contract.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyMapping, PyTuple, PyType};
use sc_compose_config::{AllowedRoot, ConfigWarning};
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeReceipt, BeadComposeRequest, BeadDiagnostic, BeadExecutionOptions,
    BeadId, BeadOperation, BeadOutcome, BeadRenderBy, BeadStage, BeadStageOutcome,
    BeadStageReceipt, ExecuteInput, PourAuthorization, StdProcessRunner, codes,
};
use serde_json::Value;

#[cfg(test)]
#[path = "../../../crates/test-support/fs_fixture.rs"]
mod fs_fixture;

#[pyclass(name = "EffectiveRoots", get_all)]
#[derive(Clone, Debug)]
struct PyEffectiveRoots {
    roots: Vec<BTreeMap<String, String>>,
    warnings: Vec<BTreeMap<String, String>>,
}

#[pyclass(name = "ScError", module = "sc_composer_beads", frozen)]
pub(crate) struct PyScError {
    inner: sc_error::Error,
}

impl PyScError {
    fn item(&self, py: Python<'_>, key: &str) -> PyResult<Py<PyAny>> {
        json_wire_to_py(py, &self.inner.to_json())?.call_method1(py, "__getitem__", (key,))
    }
}

#[pymethods]
impl PyScError {
    #[getter]
    fn code(&self) -> &'static str {
        self.inner.code().wire()
    }
    #[getter]
    fn class_name(&self) -> &'static str {
        self.inner.class().name()
    }
    #[getter]
    fn severity(&self) -> &'static str {
        self.inner.severity().as_str()
    }
    #[getter]
    fn message(&self) -> std::borrow::Cow<'_, str> {
        self.inner.message()
    }
    #[getter]
    fn details(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.item(py, "details")
    }
    #[getter]
    fn hints(&self) -> Vec<String> {
        self.inner.fields().hints
    }
    #[getter]
    fn cause(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.item(py, "cause")
    }
    fn to_json(&self) -> String {
        self.inner.to_json()
    }
    fn __str__(&self) -> std::borrow::Cow<'_, str> {
        self.inner.message()
    }
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let code = pyo3::types::PyString::new(py, self.inner.code().wire())
            .repr()?
            .extract::<String>()?;
        let message = pyo3::types::PyString::new(py, &self.inner.message())
            .repr()?
            .extract::<String>()?;
        Ok(format!("ScError(code={code}, message={message})"))
    }
}

#[derive(Debug)]
pub(crate) enum Fail {
    Error(sc_error::Error),
    Raise(PyErr),
}
impl From<PyErr> for Fail {
    fn from(value: PyErr) -> Self {
        Self::Raise(value)
    }
}
impl From<sc_error::Error> for Fail {
    fn from(value: sc_error::Error) -> Self {
        Self::Error(value)
    }
}
pub(crate) struct Reply<T>(Result<T, Fail>);
pub(crate) fn reply<T>(body: impl FnOnce() -> Result<T, Fail>) -> Reply<T> {
    Reply(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(body))
            .unwrap_or_else(|panic| Err(Fail::Error(sc_error::Error::from_panic(panic.as_ref())))),
    )
}
impl<'py, T> IntoPyObject<'py> for Reply<T>
where
    T: IntoPyObject<'py>,
    T::Error: Into<PyErr>,
{
    type Target = PyAny;
    type Output = Bound<'py, PyAny>;
    type Error = PyErr;
    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        use pyo3::BoundObject;
        match self.0 {
            Ok(value) => Ok(value
                .into_pyobject(py)
                .map_err(Into::into)?
                .into_bound()
                .into_any()),
            Err(Fail::Error(error)) => Ok(Py::new(py, PyScError { inner: error })?
                .into_bound(py)
                .into_any()),
            Err(Fail::Raise(error)) => Err(error),
        }
    }
}

fn request_error(message: impl std::fmt::Display) -> Fail {
    Fail::Error(codes::beads_request_deserialization_failed(message))
}

const PATH_LIKE: &str = "a path-like value";
const JSON_COMPATIBLE: &str = "a JSON-compatible value";
const STRING_MAPPING: &str = "a mapping of strings to strings";
const A_STR: &str = "a str";
const A_BOOL: &str = "a bool";

/// An argument whose conversion failure is kept for the body to return.
struct Arg<T>(Result<T, (String, PyErr)>);
impl<'a, 'py, T: FromPyObject<'a, 'py>> FromPyObject<'a, 'py> for Arg<T> {
    type Error = std::convert::Infallible;
    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        Ok(Self(
            T::extract(obj).map_err(|cause| (type_name(&obj), cause.into())),
        ))
    }
}
impl<T> Arg<T> {
    fn get(self, py: Python<'_>, name: &'static str, expected: &'static str) -> Result<T, Fail> {
        self.0
            .map_err(|(given, cause)| argument(py, name, expected, given, cause))
    }
}

fn type_name(value: &Bound<'_, PyAny>) -> String {
    value
        .get_type()
        .name()
        .map_or_else(|_| "object".to_owned(), |name| name.to_string())
}

fn fatal(py: Python<'_>, cause: &PyErr) -> bool {
    use pyo3::exceptions::{PyKeyboardInterrupt, PyMemoryError, PySystemExit};
    cause.is_instance_of::<PyKeyboardInterrupt>(py)
        || cause.is_instance_of::<PySystemExit>(py)
        || cause.is_instance_of::<PyMemoryError>(py)
}

fn argument(
    py: Python<'_>,
    name: &'static str,
    expected: &'static str,
    given: String,
    cause: PyErr,
) -> Fail {
    if fatal(py, &cause) {
        return Fail::Raise(cause);
    }
    Fail::Error(sc_error::Error::argument(name, expected, given).with_source(cause.to_string()))
}

fn coerce_path(
    py: Python<'_>,
    value: &Bound<'_, PyAny>,
    name: &'static str,
) -> Result<PathBuf, Fail> {
    let fspath = py.import("os")?.getattr("fspath")?;
    fspath
        .call1((value,))
        .and_then(|path| path.extract::<String>())
        .map(PathBuf::from)
        .map_err(|cause| argument(py, name, PATH_LIKE, type_name(value), cause))
}

fn validate_json_input(value: &Bound<'_, PyAny>) -> PyResult<()> {
    if let Ok(dict) = value.cast::<PyDict>() {
        for (key, item) in dict.iter() {
            key.extract::<String>()?;
            validate_json_input(&item)?;
        }
    } else if let Ok(items) = value.cast::<PyList>() {
        for item in items.iter() {
            validate_json_input(&item)?;
        }
    } else if let Ok(items) = value.cast::<PyTuple>() {
        for item in items.iter() {
            validate_json_input(&item)?;
        }
    }
    Ok(())
}

fn py_to_json(py: Python<'_>, name: &'static str, value: &Bound<'_, PyAny>) -> Result<Value, Fail> {
    let dumps = py.import("json")?.getattr("dumps")?;
    let serialized = dumps
        .call1((value,))
        .and_then(|text| text.extract::<String>())
        .map_err(|cause| {
            if cause.is_instance_of::<pyo3::exceptions::PyRecursionError>(py) {
                request_error(format_args!("{name} is nested too deeply"))
            } else {
                argument(py, name, JSON_COMPATIBLE, type_name(value), cause)
            }
        })?;
    let parsed = sc_composer_beads::parse_json_value(&serialized)?;
    validate_json_input(value)
        .map_err(|cause| argument(py, name, JSON_COMPATIBLE, type_name(value), cause))?;
    Ok(parsed)
}

fn json_to_py(py: Python<'_>, value: &impl serde::Serialize) -> Result<Py<PyAny>, Fail> {
    let serialized = serde_json::to_string(value)
        .map_err(|error| Fail::Error(codes::beads_output_serialization_failed(error)))?;
    Ok(json_wire_to_py(py, &serialized)?)
}

fn json_wire_to_py(py: Python<'_>, serialized: &str) -> PyResult<Py<PyAny>> {
    Ok(py
        .import("json")?
        .call_method1("loads", (serialized,))?
        .unbind())
}

fn operation_from_str(value: &str) -> Result<BeadOperation, Fail> {
    serde_json::from_value(Value::String(value.to_owned())).map_err(request_error)
}

fn parse_bead_variables(
    py: Python<'_>,
    name: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> Result<BTreeMap<String, String>, Fail> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    value
        .cast::<PyMapping>()
        .map_err(|cause| argument(py, name, STRING_MAPPING, type_name(value), cause.into()))?;
    let dict = py.import("builtins")?.getattr("dict")?;
    dict.call1((value,))
        .and_then(|mapping| mapping.extract::<BTreeMap<String, String>>())
        .map_err(|cause| argument(py, name, STRING_MAPPING, type_name(value), cause))
}

#[pyclass(name = "BeadOperation")]
struct PyBeadOperation;

#[pyclass(name = "PourAuthorization")]
struct PyPourAuthorization;

#[pymethods]
impl PyPourAuthorization {
    #[classattr]
    const CREATE_PERSISTENT_BEADS: &'static str = PourAuthorization::CreatePersistentBeads.as_str();
}

#[pyclass(name = "BeadStage")]
struct PyBeadStage;

#[pyclass(name = "BeadStageOutcome", get_all)]
#[derive(Clone, Debug)]
struct PyBeadStageOutcome {
    kind: String,
    code: Option<String>,
}

#[pyclass(name = "BeadOutcome", get_all)]
#[derive(Clone, Debug)]
struct PyBeadOutcome {
    kind: String,
    code: Option<String>,
}

#[pyclass(name = "BeadStageReceipt", get_all)]
#[derive(Clone, Debug)]
struct PyBeadStageReceipt {
    stage: String,
    argv: Vec<String>,
    exit_status: Option<i32>,
    elapsed_ms: u64,
    stdout_excerpt: String,
    stderr_excerpt: String,
    outcome: PyBeadStageOutcome,
}

#[pyclass(name = "BeadComposeReceipt")]
#[derive(Debug)]
struct PyBeadComposeReceipt {
    wire: String,
    #[pyo3(get)]
    schema: String,
    #[pyo3(get)]
    operation: String,
    #[pyo3(get)]
    rendered_formula: String,
    #[pyo3(get)]
    stages: Vec<PyBeadStageReceipt>,
    #[pyo3(get)]
    outcome: PyBeadOutcome,
    #[pyo3(get)]
    pour_mode: Option<String>,
    #[pyo3(get)]
    graph: Option<Py<PyAny>>,
    /// Edges to repair after a `BEADS_GRAPH_EDGE_MISSING` refusal, each a
    /// `{"from", "to", "type"}` mapping; empty otherwise.
    #[pyo3(get)]
    missing_edges: Py<PyAny>,
    #[pyo3(get)]
    error: Option<Py<PyAny>>,
    #[pyo3(get)]
    ephemeral_paths: Vec<String>,
}

#[pymethods]
impl PyBeadComposeReceipt {
    /// Decode a versioned Rust receipt into the Python receipt surface.
    #[classmethod]
    fn from_json(class: &Bound<'_, PyType>, receipt_json: Arg<String>) -> Reply<Self> {
        reply(|| {
            let text = receipt_json.get(class.py(), "receipt_json", A_STR)?;
            let receipt = serde_json::from_str::<BeadComposeReceipt>(&text).map_err(|source| {
                Fail::Error(codes::beads_receipt_deserialization_failed(format!(
                    "failed to decode receipt: {source}"
                )))
            })?;
            Self::from_rust_with_extras(class.py(), receipt, None, &[])
        })
    }

    /// Return the canonical Rust receipt JSON as Python JSON data.
    fn to_json(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_wire_to_py(py, &self.wire)
    }
}

fn stage_outcome(inner: &BeadStageOutcome) -> PyBeadStageOutcome {
    PyBeadStageOutcome {
        kind: inner.as_str().to_owned(),
        code: match inner {
            BeadStageOutcome::Failed { code } => Some(code.clone()),
            _ => None,
        },
    }
}

fn stage_receipt(inner: &BeadStageReceipt) -> PyBeadStageReceipt {
    PyBeadStageReceipt {
        stage: inner.stage.as_str().to_owned(),
        argv: inner.argv.clone(),
        exit_status: inner.exit_status,
        elapsed_ms: inner.elapsed_ms,
        stdout_excerpt: inner.stdout_excerpt.clone(),
        stderr_excerpt: inner.stderr_excerpt.clone(),
        outcome: stage_outcome(&inner.outcome),
    }
}

fn outcome(inner: &BeadOutcome) -> PyBeadOutcome {
    let code = match inner {
        BeadOutcome::Refused { code } | BeadOutcome::Failed { code } => Some(code.clone()),
        _ => None,
    };
    PyBeadOutcome {
        kind: inner.as_str().to_owned(),
        code,
    }
}

impl PyBeadComposeReceipt {
    fn from_rust_with_extras(
        py: Python<'_>,
        inner: BeadComposeReceipt,
        diagnostic: Option<&BeadDiagnostic>,
        ephemeral_paths: &[&str],
    ) -> Result<Self, Fail> {
        let wire_error =
            |message: String| Fail::Error(codes::beads_output_serialization_failed(message));
        let wire = serde_json::to_string(&sc_composer_beads::ReceiptOutput {
            receipt: &inner,
            error: diagnostic,
            ephemeral_paths,
        })
        .map_err(|serialization| wire_error(serialization.to_string()))?;
        let error = diagnostic
            .map(|diagnostic| json_to_py(py, diagnostic))
            .transpose()?;
        let graph = inner
            .graph
            .as_ref()
            .map(|graph| json_to_py(py, graph))
            .transpose()?;
        let missing_edges = json_to_py(py, &inner.missing_edges)?;
        Ok(Self {
            wire,
            schema: inner.schema,
            operation: inner.operation.as_str().to_owned(),
            rendered_formula: inner.rendered_formula.display().to_string(),
            stages: inner.stages.iter().map(stage_receipt).collect(),
            outcome: outcome(&inner.outcome),
            pour_mode: inner.pour_mode.map(|mode| mode.as_str().to_owned()),
            graph,
            missing_edges,
            error,
            ephemeral_paths: ephemeral_paths
                .iter()
                .map(|path| (*path).to_owned())
                .collect(),
        })
    }
}

#[pyclass(name = "BeadComposeRequest")]
#[derive(Clone, Debug)]
struct PyBeadComposeRequest {
    inner: BeadComposeRequest,
}

macro_rules! py_request_getters {
    ($class:ident { $($name:ident -> $return:ty : $body:expr)* } extra { $($extra:tt)* }) => {
        #[pymethods]
        impl $class {
            $(#[getter] fn $name(&self) -> $return { ($body)(self) })*
            $($extra)*
        }
    };
}

py_request_getters! {
    PyBeadComposeRequest {
        schema -> String: |this: &PyBeadComposeRequest| this.inner.schema.clone()
        operation -> &'static str: |this: &PyBeadComposeRequest| this.inner.operation.as_str()
        working_directory -> String: |this: &PyBeadComposeRequest| this.inner.working_directory.display().to_string()
        template -> String: |this: &PyBeadComposeRequest| this.inner.template.display().to_string()
        rendered_formula -> String: |this: &PyBeadComposeRequest| this.inner.rendered_formula.display().to_string()
        formula_name -> Option<String>: |this: &PyBeadComposeRequest| this.inner.formula_name.as_ref().map(ToString::to_string)
        bead_variables -> BTreeMap<String, String>: |this: &PyBeadComposeRequest| this.inner.bead_variables.clone()
        bd_executable -> Option<String>: |this: &PyBeadComposeRequest| this.inner.bd_executable.as_ref().map(|path| path.display().to_string())
        pour_authorization -> Option<&'static str>: |this: &PyBeadComposeRequest| this.inner.pour_authorization.map(PourAuthorization::as_str)
        parent -> Option<String>: |this: &PyBeadComposeRequest| this.inner.parent.as_ref().map(ToString::to_string)
        r#ref -> Option<String>: |this: &PyBeadComposeRequest| this.inner.ref_.as_ref().map(ToString::to_string)
        expand_relation_rules -> bool: |this: &PyBeadComposeRequest| this.inner.expand_relation_rules
    }
    extra {
    #[staticmethod]
    #[pyo3(signature = (working_directory, template, rendered_formula, compose_variables, *, operation=Arg(Ok(BeadOperation::Render.as_str().to_owned())), formula_name=Arg(Ok(None)), bead_variables=None, bd_executable=None, pour_authorization=Arg(Ok(None)), parent=Arg(Ok(None)), r#ref=Arg(Ok(None)), relations=None, expand_relation_rules=Arg(Ok(false)), schema=Arg(Ok(BEADS_SCHEMA_V1.to_owned()))), text_signature = "(working_directory, template, rendered_formula, compose_variables, *, operation=..., formula_name=None, bead_variables=None, bd_executable=None, pour_authorization=None, parent=None, ref=None, relations=None, expand_relation_rules=False, schema=...)")]
    #[allow(
        clippy::too_many_arguments,
        reason = "The Python constructor mirrors the complete versioned Rust request contract."
    )]
    fn create(
        py: Python<'_>,
        working_directory: &Bound<'_, PyAny>,
        template: &Bound<'_, PyAny>,
        rendered_formula: &Bound<'_, PyAny>,
        compose_variables: &Bound<'_, PyAny>,
        operation: Arg<String>,
        formula_name: Arg<Option<String>>,
        bead_variables: Option<&Bound<'_, PyAny>>,
        bd_executable: Option<&Bound<'_, PyAny>>,
        pour_authorization: Arg<Option<String>>,
        parent: Arg<Option<String>>,
        r#ref: Arg<Option<String>>,
        relations: Option<&Bound<'_, PyAny>>,
        expand_relation_rules: Arg<bool>,
        schema: Arg<String>,
    ) -> Reply<Self> {
        reply(|| {
        let operation = operation.get(py, "operation", A_STR)?;
        let formula_name = formula_name.get(py, "formula_name", A_STR)?;
        let pour_authorization = pour_authorization.get(py, "pour_authorization", A_STR)?;
        let parent = parent.get(py, "parent", A_STR)?;
        let r#ref = r#ref.get(py, "ref", A_STR)?;
        let schema = schema.get(py, "schema", A_STR)?;
        let given = type_name(compose_variables);
        let compose_variables = py_to_json(py, "compose_variables", compose_variables)?
            .as_object()
            .cloned()
            .ok_or_else(|| sc_error::Error::argument("compose_variables", "a mapping of strings to JSON-compatible values", given))?;
        let pour_authorization = pour_authorization
            .map(|authorization| PourAuthorization::try_from(authorization.as_str()))
            .transpose()?;
        let operation = operation_from_str(&operation)?;
        let formula_name = formula_name
            .map(|name| sc_composer_beads::FormulaName::for_operation(operation, name))
            .transpose()?
            .flatten();
        Ok(Self {
            inner: BeadComposeRequest {
                allowed_roots: Vec::new(),
                schema: schema.clone(),
                operation,
                working_directory: coerce_path(py, working_directory, "working_directory")?,
                template: coerce_path(py, template, "template")?,
                rendered_formula: coerce_path(py, rendered_formula, "rendered_formula")?,
                compose_variables,
                formula_name,
                bead_variables: parse_bead_variables(py, "bead_variables", bead_variables)?,
                bd_executable: bd_executable
                    .map(|value| coerce_path(py, value, "bd_executable"))
                    .transpose()?,
                pour_authorization,
                parent: parent.map(sc_composer_beads::BeadId::new).transpose()?,
                ref_: r#ref.map(sc_composer_beads::GraphRef::new).transpose()?,
                expand_relation_rules: expand_relation_rules.get(py, "expand_relation_rules", A_BOOL)?,
                relations: relations
                    .map(|value| {
                        py_to_json(py, "relations", value).and_then(|value| {
                            sc_composer_beads::parse_relations(value).map_err(Fail::Error)
                        })
                    })
                    .transpose()?
                    .unwrap_or_default(),
            },
        })
        })
    }

    #[getter]
    fn compose_variables(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_wire_to_py(py, &Value::Object(self.inner.compose_variables.clone()).to_string())
    }

    #[getter]
    fn relations(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let wire = serde_json::to_string(&self.inner.relations)
            .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?;
        json_wire_to_py(py, &wire)
    }
    }
}

fn load_execution_config(
    py: Python<'_>,
    working_directory: &Path,
) -> Result<(Vec<PathBuf>, Option<PathBuf>), Fail> {
    let settings = sc_composer_beads::request_preflight(|| {
        sc_compose_config::load_workspace_from(working_directory).map_err(|source| {
            sc_composer_beads::error::template_path_invalid(working_directory, Some(source.into()))
        })
    })?;
    let warnings = py.import("warnings")?;
    for warning in &settings.warnings {
        warnings.call_method1("warn", (warning.coded_message(),))?;
    }
    Ok((settings.allowed_root_paths(), settings.bd_executable))
}

/// Delivers warnings; an ordinary warning error is ignored so a receipt survives warnings-as-errors.
pub(crate) fn warn_diagnostics(py: Python<'_>, diagnostics: &[BeadDiagnostic]) -> Result<(), Fail> {
    let delivered = py.import("warnings").and_then(|warnings| {
        for d in diagnostics {
            warnings.call_method1("warn", (d.coded_message(),))?;
        }
        Ok(())
    });
    match delivered {
        Err(cause) if fatal(py, &cause) => Err(Fail::Raise(cause)),
        _ => Ok(()),
    }
}

#[pyfunction]
fn load_allowed_roots(py: Python<'_>, start: &Bound<'_, PyAny>) -> Reply<PyEffectiveRoots> {
    reply(|| {
        let start = coerce_path(py, start, "start")?;
        let settings = sc_compose_config::load_from(&start)?;
        Ok(PyEffectiveRoots {
            roots: settings
                .allowed_roots
                .iter()
                .map(AllowedRoot::fields)
                .collect(),
            warnings: settings
                .warnings
                .iter()
                .map(ConfigWarning::fields)
                .collect(),
        })
    })
}

mod direct;

fn project_receipt(
    py: Python<'_>,
    receipt: BeadComposeReceipt,
    refusal: Option<&BeadDiagnostic>,
    ephemeral_paths: &[&str],
    diagnostics: &[BeadDiagnostic],
) -> Result<PyBeadComposeReceipt, Fail> {
    warn_diagnostics(py, diagnostics)?;
    PyBeadComposeReceipt::from_rust_with_extras(py, receipt, refusal, ephemeral_paths)
}

fn execute_revision(
    py: Python<'_>,
    request: Arg<PyRef<'_, PyBeadComposeRequest>>,
    operation: Option<BeadOperation>,
    render_by: Arg<String>,
    strict: Arg<bool>,
    root: Arg<Option<String>>,
    allow_uncommitted: Arg<bool>,
) -> Result<PyBeadComposeReceipt, Fail> {
    let request = request.get(py, "request", "a BeadComposeRequest")?;
    let render_by = render_by.get(py, "render_by", A_STR)?;
    let render_by = BeadRenderBy::try_from(render_by.as_str()).map_err(request_error)?;
    let strict = strict.get(py, "strict", A_BOOL)?;
    let root = root.get(py, "root", A_STR)?;
    let allow_uncommitted = allow_uncommitted.get(py, "allow_uncommitted", A_BOOL)?;
    let mut inner = request.inner.clone();
    inner.operation = operation.unwrap_or(inner.operation);
    let root = root.map(BeadId::new).transpose().map_err(Fail::Error)?;
    let (host_roots, bd) = load_execution_config(py, &inner.working_directory)?;
    let options = BeadExecutionOptions { render_by, strict };
    let outcome = py
        .detach(|| {
            let mut input = ExecuteInput::new(&inner, &options, &StdProcessRunner);
            input.root = root;
            input.allow_uncommitted = allow_uncommitted;
            input.host_roots = &host_roots;
            input.bd = bd.as_deref();
            sc_composer_beads::execute(input)
        })
        .map_err(Fail::Error)?;
    project_receipt(
        py,
        outcome.receipt,
        outcome.refusal.as_ref(),
        &[],
        &outcome.diagnostics,
    )
}

macro_rules! fixed_operation {
    ($name:ident, $operation:expr) => {
        #[pyfunction(signature = (request, *, render_by=Arg(Ok("sc-compose".to_owned())), strict=Arg(Ok(false))), text_signature = "(request, *, render_by='sc-compose', strict=False)")]
        fn $name(
            py: Python<'_>,
            request: Arg<PyRef<'_, PyBeadComposeRequest>>,
            render_by: Arg<String>,
            strict: Arg<bool>,
        ) -> Reply<PyBeadComposeReceipt> {
            reply(|| execute_revision(py, request, $operation, render_by, strict, Arg(Ok(None)), Arg(Ok(false))))
        }
    };
}

fixed_operation!(execute, None);
fixed_operation!(render, Some(BeadOperation::Render));
fixed_operation!(validate, Some(BeadOperation::Validate));

#[pyfunction(signature = (request, *, render_by=Arg(Ok("sc-compose".to_owned())), strict=Arg(Ok(false)), root=Arg(Ok(None))), text_signature = "(request, *, render_by='sc-compose', strict=False, root=None)")]
fn preview_pour(
    py: Python<'_>,
    request: Arg<PyRef<'_, PyBeadComposeRequest>>,
    render_by: Arg<String>,
    strict: Arg<bool>,
    root: Arg<Option<String>>,
) -> Reply<PyBeadComposeReceipt> {
    pour(py, request, render_by, strict, root, Arg(Ok(true)))
}

#[pyfunction(signature = (request, *, render_by=Arg(Ok("sc-compose".to_owned())), strict=Arg(Ok(false)), root=Arg(Ok(None)), dry_run=Arg(Ok(false))), text_signature = "(request, *, render_by='sc-compose', strict=False, root=None, dry_run=False)")]
fn pour(
    py: Python<'_>,
    request: Arg<PyRef<'_, PyBeadComposeRequest>>,
    render_by: Arg<String>,
    strict: Arg<bool>,
    root: Arg<Option<String>>,
    dry_run: Arg<bool>,
) -> Reply<PyBeadComposeReceipt> {
    reply(|| {
        let operation = BeadOperation::pour(dry_run.get(py, "dry_run", A_BOOL)?);
        execute_revision(
            py,
            request,
            Some(operation),
            render_by,
            strict,
            root,
            Arg(Ok(false)),
        )
    })
}

fixed_operation!(preview_attach, Some(BeadOperation::PreviewAttach));
fixed_operation!(attach, Some(BeadOperation::Attach));

#[pyfunction(signature = (request, *, render_by=Arg(Ok("sc-compose".to_owned())), strict=Arg(Ok(false)), root=Arg(Ok(None)), dry_run=Arg(Ok(false)), allow_uncommitted=Arg(Ok(false))), text_signature = "(request, *, render_by='sc-compose', strict=False, root=None, dry_run=False, allow_uncommitted=False)")]
fn repour(
    py: Python<'_>,
    request: Arg<PyRef<'_, PyBeadComposeRequest>>,
    render_by: Arg<String>,
    strict: Arg<bool>,
    root: Arg<Option<String>>,
    dry_run: Arg<bool>,
    allow_uncommitted: Arg<bool>,
) -> Reply<PyBeadComposeReceipt> {
    reply(|| {
        let operation = BeadOperation::repour(dry_run.get(py, "dry_run", A_BOOL)?);
        execute_revision(
            py,
            request,
            Some(operation),
            render_by,
            strict,
            root,
            allow_uncommitted,
        )
    })
}

#[pyfunction(signature = (request, *, render_by=Arg(Ok("sc-compose".to_owned())), strict=Arg(Ok(false)), root=Arg(Ok(None)), allow_uncommitted=Arg(Ok(false))), text_signature = "(request, *, render_by='sc-compose', strict=False, root=None, allow_uncommitted=False)")]
fn preview_repour(
    py: Python<'_>,
    request: Arg<PyRef<'_, PyBeadComposeRequest>>,
    render_by: Arg<String>,
    strict: Arg<bool>,
    root: Arg<Option<String>>,
    allow_uncommitted: Arg<bool>,
) -> Reply<PyBeadComposeReceipt> {
    repour(
        py,
        request,
        render_by,
        strict,
        root,
        Arg(Ok(true)),
        allow_uncommitted,
    )
}

#[pymodule]
#[pyo3(name = "_native")]
fn native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("BEADS_SCHEMA_V1", BEADS_SCHEMA_V1)?;
    for code in codes::GRAPH_CODES {
        module.add(code.wire(), code.wire())?;
    }
    module.add_class::<PyScError>()?;
    module.add_class::<PyBeadOperation>()?;
    module.add_class::<PyPourAuthorization>()?;
    module.add_class::<PyBeadStage>()?;
    let operation = module.getattr("BeadOperation")?;
    for value in BeadOperation::ALL {
        let name = value.as_str();
        operation.setattr(name.to_ascii_uppercase(), name)?;
    }
    let stage = module.getattr("BeadStage")?;
    for value in BeadStage::ALL {
        let name = value.as_str();
        stage.setattr(name.to_ascii_uppercase(), name)?;
    }
    module.add_class::<PyBeadStageOutcome>()?;
    module.add_class::<PyBeadOutcome>()?;
    module.add_class::<PyBeadStageReceipt>()?;
    module.add_class::<PyBeadComposeReceipt>()?;
    module.add_class::<PyBeadComposeRequest>()?;
    module.add_class::<PyEffectiveRoots>()?;
    module.add_function(wrap_pyfunction!(execute, module)?)?;
    module.add_function(wrap_pyfunction!(load_allowed_roots, module)?)?;
    module.add_function(wrap_pyfunction!(render, module)?)?;
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    module.add_function(wrap_pyfunction!(preview_pour, module)?)?;
    module.add_function(wrap_pyfunction!(pour, module)?)?;
    module.add_function(wrap_pyfunction!(direct::pour_formula, module)?)?;
    module.add_function(wrap_pyfunction!(preview_attach, module)?)?;
    module.add_function(wrap_pyfunction!(attach, module)?)?;
    module.add_function(wrap_pyfunction!(repour, module)?)?;
    module.add_function(wrap_pyfunction!(preview_repour, module)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::fs_fixture::temp_root;

    use super::*;
    use serde_json::json;

    fn document(error: &PyScError) -> Value {
        serde_json::from_str(&error.inner.to_json()).unwrap()
    }

    #[test]
    fn typed_errors_keep_details_through_one_branch() {
        let output = sc_composer_beads::error::output_path_invalid(
            &PathBuf::from("out.formula.toml"),
            "must be inside",
        );
        let value = PyScError { inner: output };
        assert_eq!(value.code(), "BEADS_OUTPUT_PATH_INVALID");
        assert_eq!(document(&value)["details"]["field"], "rendered_formula");
        assert_eq!(document(&value)["details"]["value"], "out.formula.toml");
        assert_eq!(
            document(&value)["details"]["path_rule"]["rule"],
            "must be inside"
        );
        let Fail::Error(error) = request_error("bad") else {
            panic!("request error is native")
        };
        let plain = PyScError { inner: error };
        assert_eq!(document(&plain)["details"]["stage"], "request");
        assert_eq!(plain.code(), "BEADS_REQUEST_DESERIALIZATION_FAILED");
    }

    #[test]
    fn request_creation_preserves_library_preflight_documents() {
        Python::initialize();
        Python::attach(|py| {
            let path = pyo3::types::PyString::new(py, ".");
            let variables = pyo3::types::PyDict::new(py);
            for (authorization, parent) in [(Some("invalid"), None), (None, Some("bad id"))] {
                let expected = if let Some(authorization) = authorization {
                    sc_composer_beads::request_preflight(|| {
                        PourAuthorization::try_from(authorization)
                    })
                    .unwrap_err()
                } else {
                    sc_composer_beads::request_preflight(|| BeadId::new("bad id".to_owned()))
                        .unwrap_err()
                };
                let result = PyBeadComposeRequest::create(
                    py,
                    path.as_any(),
                    path.as_any(),
                    path.as_any(),
                    variables.as_any(),
                    Arg(Ok("render".to_owned())),
                    Arg(Ok(None)),
                    None,
                    None,
                    Arg(Ok(authorization.map(str::to_owned))),
                    Arg(Ok(parent.map(str::to_owned))),
                    Arg(Ok(None)),
                    None,
                    Arg(Ok(false)),
                    Arg(Ok(BEADS_SCHEMA_V1.to_owned())),
                );
                let Err(Fail::Error(actual)) = result.0 else {
                    panic!("expected native request error");
                };
                assert_eq!(actual.to_json(), expected.to_json());
            }
        });
    }

    #[test]
    fn request_constructor_errors_carry_a_stage() {
        let errors = [
            PourAuthorization::try_from("invalid").unwrap_err(),
            sc_composer_beads::FormulaName::for_operation(BeadOperation::Attach, "bad name".into())
                .unwrap_err(),
            BeadId::new("bad id").unwrap_err(),
            sc_composer_beads::GraphRef::new("bad ref").unwrap_err(),
            sc_composer_beads::parse_relations(json!("not a list")).unwrap_err(),
        ];
        for error in errors {
            assert!(
                sc_composer_beads::error::error_stage(&error).is_some(),
                "{}",
                error.code().wire()
            );
        }
    }

    #[test]
    fn unconfirmed_apply_exposes_core_recovery_and_details() {
        let error = sc_composer_beads::error::graph_apply_unconfirmed(
            vec!["bd".into(), "create".into()],
            "missing ids".into(),
            &[],
        );
        let value = PyScError { inner: error };
        let document = document(&value);
        let recovery = document["hints"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap();
        assert!(recovery.contains("Reconcile"));
        assert_eq!(document["details"]["graph_command"]["cause"], "missing ids");
    }

    #[test]
    fn output_serialization_code_is_registered() {
        assert!(
            include_str!("../../../docs/error-code-registry.md")
                .contains(codes::BEADS_OUTPUT_SERIALIZATION_FAILED.wire())
        );
    }

    #[test]
    fn output_serialization_failures_keep_code_and_python_errors_are_raised() {
        struct Unserializable;
        impl serde::Serialize for Unserializable {
            fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom(
                    "controlled serialization failure",
                ))
            }
        }
        Python::initialize();
        Python::attach(|py| {
            let Fail::Error(error) = json_to_py(py, &Unserializable).unwrap_err() else {
                panic!("expected native error")
            };
            assert_eq!(error.code(), codes::BEADS_OUTPUT_SERIALIZATION_FAILED);
            assert!(error.message().contains("controlled serialization failure"));
            assert!(
                json_wire_to_py(py, "{")
                    .unwrap_err()
                    .is_instance_of::<pyo3::exceptions::PyValueError>(py)
            );
        });
    }

    #[test]
    fn beads_reply_catches_a_panic() {
        let result: Reply<()> = reply(|| panic!("boom"));
        let Err(Fail::Error(error)) = result.0 else {
            panic!("expected error")
        };
        assert_eq!(error.code(), sc_error::standard::ERR_INTERNAL);
        assert!(error.message().contains("boom"));
    }

    #[test]
    fn beads_reply_raises_base_exceptions() {
        Python::initialize();
        Python::attach(|py| {
            let result: Reply<()> = reply(|| {
                Err(Fail::Raise(pyo3::exceptions::PyKeyboardInterrupt::new_err(
                    "stop",
                )))
            });
            assert!(
                result
                    .into_pyobject(py)
                    .unwrap_err()
                    .is_instance_of::<pyo3::exceptions::PyKeyboardInterrupt>(py)
            );
        });
    }

    #[test]
    fn scerror_getters_equal_the_document() {
        let error = sc_error::conformance::full_failure();
        let value = PyScError { inner: error };
        assert_eq!(value.code(), document(&value)["code"].as_str().unwrap());
        assert_eq!(
            value.class_name(),
            document(&value)["class"].as_str().unwrap()
        );
        assert_eq!(
            value.severity(),
            document(&value)["severity"].as_str().unwrap()
        );
        assert_eq!(
            value.message(),
            document(&value)["message"].as_str().unwrap()
        );
        assert_eq!(
            serde_json::from_str::<Value>(&value.to_json()).unwrap(),
            document(&value)
        );
        Python::initialize();
        Python::attach(|py| {
            let json = py.import("json").unwrap();
            let wire = json.call_method1("loads", (value.to_json(),)).unwrap();
            for key in ["details", "cause"] {
                let item = match key {
                    "details" => value.details(py),
                    _ => value.cause(py),
                };
                assert!(
                    item.unwrap()
                        .bind(py)
                        .eq(wire.get_item(key).unwrap())
                        .unwrap()
                );
            }
            let hints: Vec<String> = wire.get_item("hints").unwrap().extract().unwrap();
            assert_eq!(value.hints(), hints);
        });
    }

    #[test]
    fn adapter_matches_the_in_process_rust_render_receipt() {
        let root = temp_root("adapter-test");
        let templates = root.join("templates");
        let template = templates.join("toml-workflow.formula.toml.j2");
        let rendered_formula = root.join(".beads/formulas/toml-workflow.formula.toml");
        fs::create_dir_all(&templates).expect("test template directory must be created");
        fs::create_dir_all(
            rendered_formula
                .parent()
                .expect("rendered formula must have a parent directory"),
        )
        .expect("test formula directory must be created");
        fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/toml-workflow.formula.toml.j2"
            ),
            &template,
        )
        .expect("canonical Beads fixture must be copied");

        let request = BeadComposeRequest {
            allowed_roots: Vec::new(),
            schema: BEADS_SCHEMA_V1.to_owned(),
            operation: BeadOperation::Render,
            working_directory: root.to_path_buf(),
            template,
            rendered_formula,
            compose_variables: json!({
                "project": {"name": "sc-compose", "notes": "in-process parity"},
                "reviewers": [{"id": "ada", "name": "Ada"}],
            })
            .as_object()
            .expect("JSON fixture must be an object")
            .clone(),
            formula_name: None,
            bead_variables: BTreeMap::from([("release_name".into(), "1.7.0".into())]),
            bd_executable: None,
            pour_authorization: None,
            parent: None,
            ref_: None,
            expand_relation_rules: false,
            relations: Vec::new(),
        };

        let rust_receipt = sc_composer_beads::execute(sc_composer_beads::ExecuteInput::new(
            &request,
            &sc_composer_beads::BeadExecutionOptions::default(),
            &sc_composer_beads::StdProcessRunner,
        ))
        .map(|outcome| outcome.receipt)
        .expect("direct Rust render must succeed");
        Python::initialize();
        Python::attach(|py| {
            let request = Py::new(
                py,
                PyBeadComposeRequest {
                    inner: request.clone(),
                },
            )
            .expect("request object");
            let python_receipt = render(
                py,
                Arg(Ok(request.borrow(py))),
                Arg(Ok("sc-compose".to_owned())),
                Arg(Ok(false)),
            )
            .0
            .expect("Python adapter render must succeed");

            assert_eq!(python_receipt.schema, rust_receipt.schema);
            assert_eq!(python_receipt.operation, rust_receipt.operation.as_str());
            assert_eq!(
                python_receipt.rendered_formula,
                rust_receipt.rendered_formula.display().to_string()
            );
            assert_eq!(python_receipt.stages.len(), rust_receipt.stages.len());
            assert_eq!(python_receipt.outcome.kind, "succeeded");
        });

        fs::remove_dir_all(root).expect("test workspace must be removed");
    }
}
