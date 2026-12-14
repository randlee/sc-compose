//! Typed Python adapter for the versioned `sc-composer-beads` contract.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::path::{Path, PathBuf};

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyFloat, PyList, PyTuple, PyType};
use sc_compose_config::{AllowedRoot, ConfigWarning, SettingSource};
#[cfg(test)]
use sc_composer_beads::execute_bead_request;
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeError as RustBeadComposeError, BeadComposeReceipt,
    BeadComposeRequest, BeadExecutionOptions, BeadId, BeadOperation, BeadOutcome, BeadRenderBy,
    BeadStage, BeadStageOutcome, BeadStageReceipt, PourAuthorization,
    execute_bead_request_with_options, execute_graph_revision_with_options,
    revision_options_for_request,
};
use serde_json::Value;

const REQUEST_STAGE: &str = "request";
const RECEIPT_STAGE: &str = "receipt";
const OUTPUT_STAGE: &str = "output";

#[pyclass(name = "EffectiveRoots")]
#[derive(Clone, Debug)]
struct PyEffectiveRoots {
    roots: Vec<AllowedRoot>,
    warnings: Vec<ConfigWarning>,
}

fn setting_source_name(source: &SettingSource) -> String {
    match source {
        SettingSource::BuiltIn => "built_in".to_owned(),
        SettingSource::DropIn(path) => format!("drop_in:{}", path.display()),
        SettingSource::User(path) => format!("user:{}", path.display()),
        SettingSource::Project(path) => format!("project:{}", path.display()),
        SettingSource::Local(path) => format!("local:{}", path.display()),
        SettingSource::Env(name) => format!("env:{name}"),
    }
}

#[pymethods]
impl PyEffectiveRoots {
    #[getter]
    fn roots(&self) -> Vec<BTreeMap<String, String>> {
        self.roots
            .iter()
            .map(|root| {
                BTreeMap::from([
                    ("name".to_owned(), root.name.clone()),
                    ("path".to_owned(), root.path.display().to_string()),
                    ("source".to_owned(), setting_source_name(&root.source)),
                ])
            })
            .collect()
    }

    #[getter]
    fn warnings(&self) -> Vec<BTreeMap<String, String>> {
        self.warnings
            .iter()
            .map(|warning| {
                BTreeMap::from([
                    ("code".to_owned(), warning.code().to_owned()),
                    ("message".to_owned(), format!("{warning:?}")),
                ])
            })
            .collect()
    }
}

static BEAD_ERROR_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn bead_error_type(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    let class = BEAD_ERROR_TYPE.get_or_try_init(py, || {
        let source = CString::new(include_str!("exception.py"))
            .expect("embedded exception source has no NUL bytes");
        let helpers = PyModule::from_code(
            py,
            &source,
            c"<sc-composer-beads-exception>",
            c"sc_composer_beads._exception_helpers",
        )?;
        Ok::<_, PyErr>(
            helpers
                .getattr("BeadComposeError")?
                .cast_into::<PyType>()?
                .unbind(),
        )
    })?;
    Ok(class.bind(py).clone())
}

fn error(
    py: Python<'_>,
    code: impl Into<String>,
    stage: Option<&str>,
    message: impl Into<String>,
) -> PyErr {
    error_with_details(py, &code.into(), stage, &message.into(), None)
}

/// Builds the typed `BeadComposeError`, or the adapter's one fallback when the
/// class cannot be loaded.
fn error_with_details(
    py: Python<'_>,
    code: &str,
    stage: Option<&str>,
    message: &str,
    details: Option<BTreeMap<String, String>>,
) -> PyErr {
    match bead_error_type(py) {
        Ok(class) => match details {
            Some(details) => PyErr::from_type(
                class,
                (
                    code.to_owned(),
                    message.to_owned(),
                    stage.map(str::to_owned),
                    details,
                ),
            ),
            None => PyErr::from_type(
                class,
                (
                    code.to_owned(),
                    message.to_owned(),
                    stage.map(str::to_owned),
                ),
            ),
        },
        Err(construction_error) => fallback_error(py, code, stage, message, &construction_error),
    }
}

/// The fallback when the typed class cannot be loaded: a plain `Exception`
/// that still carries the stable `code`, `stage` and `message` as attributes
/// and in its text, with the construction failure.
fn fallback_error(
    py: Python<'_>,
    code: &str,
    stage: Option<&str>,
    message: &str,
    construction_error: &PyErr,
) -> PyErr {
    let error = pyo3::exceptions::PyException::new_err(format!(
        "{message} [{code}] (typed exception construction failed: {construction_error})"
    ));
    let value = error.value(py);
    match value
        .setattr("code", code)
        .and_then(|()| value.setattr("message", message))
        .and_then(|()| value.setattr("stage", stage))
    {
        Ok(()) => error,
        Err(attribute_error) => attribute_error,
    }
}

fn request_error(py: Python<'_>, message: impl Into<String>) -> PyErr {
    error(
        py,
        RustBeadComposeError::REQUEST_DESERIALIZATION_FAILED_CODE,
        Some(REQUEST_STAGE),
        message,
    )
}

fn output_serialization_error(py: Python<'_>, message: impl Into<String>) -> PyErr {
    error(
        py,
        RustBeadComposeError::OUTPUT_SERIALIZATION_FAILED_CODE,
        Some(OUTPUT_STAGE),
        message,
    )
}

fn receipt_deserialization_error(py: Python<'_>, message: impl Into<String>) -> PyErr {
    error(
        py,
        RustBeadComposeError::RECEIPT_DESERIALIZATION_FAILED_CODE,
        Some(RECEIPT_STAGE),
        message,
    )
}

fn rust_error_stage(error_kind: &RustBeadComposeError) -> &'static str {
    error_kind.stage().map_or(REQUEST_STAGE, BeadStage::as_str)
}

fn rust_error_to_pyerr(py: Python<'_>, error_kind: &RustBeadComposeError) -> PyErr {
    let error = error_with_details(
        py,
        error_kind.code(),
        Some(rust_error_stage(error_kind)),
        &error_kind.to_string(),
        rust_error_details(error_kind),
    );
    if matches!(
        error_kind,
        RustBeadComposeError::GraphPlanChanged { .. }
            | RustBeadComposeError::GraphPlanPathInvalid { .. }
            | RustBeadComposeError::GraphDirty
            | RustBeadComposeError::GraphDirtyUnknown { .. }
            | RustBeadComposeError::GraphApplyPartial { .. }
    ) && let Ok(envelope) = serde_json::to_value(error_kind)
    {
        let value = error.value(py);
        if let Some(details) = envelope.get("details") {
            let details = match json_to_py(py, details) {
                Ok(details) => details,
                Err(error) => return error,
            };
            if let Err(error) = value.setattr("_details", details) {
                return error;
            }
        }
        if let Some(recovery) = envelope.get("recovery").and_then(Value::as_str)
            && let Err(error) = value.setattr("_recovery", recovery)
        {
            return error;
        }
    }
    error
}

/// Structured `details` of the errors that name an offending field value.
fn rust_error_details(error_kind: &RustBeadComposeError) -> Option<BTreeMap<String, String>> {
    let (field, value, rule) = match error_kind {
        RustBeadComposeError::OutputPathInvalid { path, rule } => (
            "rendered_formula".to_owned(),
            path.to_string_lossy().into_owned(),
            rule.clone(),
        ),
        RustBeadComposeError::GraphIdInvalid { field, value } => (
            field.as_str().to_owned(),
            value.clone(),
            field.rule().to_owned(),
        ),
        _ => return None,
    };
    Some(BTreeMap::from([
        ("field".to_owned(), field),
        ("value".to_owned(), value),
        ("rule".to_owned(), rule),
    ]))
}

fn coerce_path(py: Python<'_>, value: &Bound<'_, PyAny>, field: &str) -> PyResult<PathBuf> {
    let os = py.import("os")?;
    let path = os
        .call_method1("fspath", (value,))?
        .extract::<String>()
        .map_err(|_error| request_error(py, format!("{field} must be a path-like string")))?;
    Ok(PathBuf::from(path))
}

fn validate_json_input(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<()> {
    if let Ok(dict) = value.cast::<PyDict>() {
        for (key, item) in dict.iter() {
            key.extract::<String>().map_err(|_error| {
                request_error(py, "compose_variables object keys must be strings")
            })?;
            validate_json_input(py, &item)?;
        }
    } else if let Ok(items) = value.cast::<PyList>() {
        for item in items.iter() {
            validate_json_input(py, &item)?;
        }
    } else if let Ok(items) = value.cast::<PyTuple>() {
        for item in items.iter() {
            validate_json_input(py, &item)?;
        }
    } else if let Ok(number) = value.cast::<PyFloat>()
        && !number.value().is_finite()
    {
        return Err(request_error(
            py,
            "compose_variables floating-point values must be finite",
        ));
    }
    Ok(())
}

fn py_to_json(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Value> {
    validate_json_input(py, value)?;
    let json = py
        .import("json")
        .map_err(|error| request_error(py, error.to_string()))?;
    let serialized = json
        .call_method1("dumps", (value,))
        .map_err(|error| request_error(py, error.to_string()))?
        .extract::<String>()
        .map_err(|error| request_error(py, error.to_string()))?;
    serde_json::from_str(&serialized).map_err(|error| request_error(py, error.to_string()))
}

fn json_to_py(py: Python<'_>, value: &Value) -> PyResult<Py<PyAny>> {
    let serialized = serde_json::to_string(value)
        .map_err(|error| output_serialization_error(py, error.to_string()))?;
    let json_module = py
        .import("json")
        .map_err(|error| output_serialization_error(py, error.to_string()))?;
    let json = json_module
        .call_method1("loads", (serialized,))
        .map_err(|error| output_serialization_error(py, error.to_string()))?
        .unbind();
    Ok(json)
}

fn operation_from_str(py: Python<'_>, value: &str) -> PyResult<BeadOperation> {
    serde_json::from_value(Value::String(value.to_owned())).map_err(|_error| {
        request_error(
            py,
            "operation must be render, validate, preview_pour, pour, preview_attach, attach, or repour",
        )
    })
}

fn parse_bead_variables(
    py: Python<'_>,
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<BTreeMap<String, String>> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let dict = value
        .cast::<PyDict>()
        .map_err(|_error| request_error(py, "bead_variables must be a string mapping"))?;
    let mut variables = BTreeMap::new();
    for (key, value) in dict.iter() {
        let key = key
            .extract::<String>()
            .map_err(|_error| request_error(py, "bead_variables keys must be strings"))?;
        let value = value
            .extract::<String>()
            .map_err(|_error| request_error(py, "bead_variables values must be strings"))?;
        variables.insert(key, value);
    }
    Ok(variables)
}

#[pyclass(name = "BeadOperation")]
struct PyBeadOperation;

#[pymethods]
impl PyBeadOperation {
    #[classattr]
    const RENDER: &'static str = BeadOperation::Render.as_str();
    #[classattr]
    const VALIDATE: &'static str = BeadOperation::Validate.as_str();
    #[classattr]
    const PREVIEW_POUR: &'static str = BeadOperation::PreviewPour.as_str();
    #[classattr]
    const POUR: &'static str = BeadOperation::Pour.as_str();
    #[classattr]
    const PREVIEW_ATTACH: &'static str = BeadOperation::PreviewAttach.as_str();
    #[classattr]
    const ATTACH: &'static str = BeadOperation::Attach.as_str();
    #[classattr]
    const REPOUR: &'static str = BeadOperation::Repour.as_str();
    #[classattr]
    const PREVIEW_REPOUR: &'static str = BeadOperation::PreviewRepour.as_str();
}

#[pyclass(name = "PourAuthorization")]
struct PyPourAuthorization;

#[pymethods]
impl PyPourAuthorization {
    #[classattr]
    const CREATE_PERSISTENT_BEADS: &'static str = PourAuthorization::CreatePersistentBeads.as_str();
}

#[pyclass(name = "BeadStage")]
struct PyBeadStage;

#[pymethods]
impl PyBeadStage {
    #[classattr]
    const RENDER: &'static str = BeadStage::Render.as_str();
    #[classattr]
    const VALIDATE: &'static str = BeadStage::Validate.as_str();
    #[classattr]
    const RESOLVE_ACTIVE_REGISTRY: &'static str = BeadStage::ResolveActiveRegistry.as_str();
    #[classattr]
    const PREVIEW_POUR: &'static str = BeadStage::PreviewPour.as_str();
    #[classattr]
    const POUR: &'static str = BeadStage::Pour.as_str();
    #[classattr]
    const PREVIEW_ATTACH: &'static str = BeadStage::PreviewAttach.as_str();
    #[classattr]
    const ATTACH: &'static str = BeadStage::Attach.as_str();
    #[classattr]
    const REPOUR: &'static str = BeadStage::Repour.as_str();
}

// RBP-F005 (documented non-fix): the enum-like receipt fields below
// (`kind`, `stage`, `operation`, `pour_mode`) are deliberately plain Python
// `str` values. The Python `str` wire value IS the public contract; a
// Python-side enum type would be an ABI/API redesign. `as_str()` on the Rust
// enums (`BeadOperation`, `BeadStage`, `BeadPourMode`, `PourAuthorization`) is
// the single source of truth for every value, the `BeadOperation` /
// `BeadStage` classattr constants expose the same set, `operation_from_str`
// validates the `operation=` argument against it, and unit tests pin the wire
// values (`pour_mode_as_str_matches_contract_wire_values`).
#[pyclass(name = "BeadStageOutcome")]
#[derive(Clone, Debug)]
struct PyBeadStageOutcome {
    #[pyo3(get)]
    kind: String,
    #[pyo3(get)]
    code: Option<String>,
}

#[pyclass(name = "BeadOutcome")]
#[derive(Clone, Debug)]
struct PyBeadOutcome {
    #[pyo3(get)]
    kind: String,
    #[pyo3(get)]
    code: Option<String>,
}

#[pyclass(name = "BeadStageReceipt")]
#[derive(Clone, Debug)]
struct PyBeadStageReceipt {
    #[pyo3(get)]
    stage: String,
    #[pyo3(get)]
    argv: Vec<String>,
    #[pyo3(get)]
    exit_status: Option<i32>,
    #[pyo3(get)]
    elapsed_ms: u64,
    #[pyo3(get)]
    stdout_excerpt: String,
    #[pyo3(get)]
    stderr_excerpt: String,
    #[pyo3(get)]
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
}

#[pymethods]
impl PyBeadComposeReceipt {
    /// Decode a versioned Rust receipt into the Python receipt surface.
    #[classmethod]
    fn from_json(class: &Bound<'_, PyType>, receipt_json: &str) -> PyResult<Self> {
        let receipt =
            serde_json::from_str::<BeadComposeReceipt>(receipt_json).map_err(|error| {
                receipt_deserialization_error(
                    class.py(),
                    format!("failed to decode receipt: {error}"),
                )
            })?;
        Self::from_rust(class.py(), receipt)
    }

    /// Return the canonical Rust receipt JSON as Python JSON data.
    fn to_json(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let value = serde_json::from_str(&self.wire).map_err(|error| {
            receipt_deserialization_error(
                py,
                format!("failed to decode receipt for JSON conversion: {error}"),
            )
        })?;
        json_to_py(py, &value)
    }
}

fn stage_outcome(inner: &BeadStageOutcome) -> PyBeadStageOutcome {
    match inner {
        BeadStageOutcome::Succeeded | BeadStageOutcome::Skipped => PyBeadStageOutcome {
            kind: inner.as_str().to_owned(),
            code: None,
        },
        BeadStageOutcome::Failed { code } => PyBeadStageOutcome {
            kind: inner.as_str().to_owned(),
            code: Some(code.clone()),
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
    fn from_rust(py: Python<'_>, inner: BeadComposeReceipt) -> PyResult<Self> {
        let wire = serde_json::to_string(&inner)
            .map_err(|error| output_serialization_error(py, error.to_string()))?;
        let graph = inner
            .graph
            .as_ref()
            .map(|graph| {
                let value = serde_json::to_value(graph)
                    .map_err(|error| output_serialization_error(py, error.to_string()))?;
                json_to_py(py, &value)
            })
            .transpose()?;
        let missing_edges = serde_json::to_value(&inner.missing_edges)
            .map_err(|error| output_serialization_error(py, error.to_string()))?;
        let missing_edges = json_to_py(py, &missing_edges)?;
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
        })
    }
}

#[pyclass(name = "BeadComposeRequest")]
#[derive(Clone, Debug)]
struct PyBeadComposeRequest {
    inner: BeadComposeRequest,
}

#[pymethods]
impl PyBeadComposeRequest {
    #[new]
    #[pyo3(signature = (working_directory, template, rendered_formula, compose_variables, *, operation=BeadOperation::Render.as_str(), formula_name=None, bead_variables=None, bd_executable=None, pour_authorization=None, parent=None, r#ref=None, relations=None, schema=BEADS_SCHEMA_V1))]
    #[allow(
        clippy::too_many_arguments,
        reason = "The Python constructor mirrors the complete versioned Rust request contract."
    )]
    fn new(
        py: Python<'_>,
        working_directory: &Bound<'_, PyAny>,
        template: &Bound<'_, PyAny>,
        rendered_formula: &Bound<'_, PyAny>,
        compose_variables: &Bound<'_, PyAny>,
        operation: &str,
        formula_name: Option<String>,
        bead_variables: Option<&Bound<'_, PyAny>>,
        bd_executable: Option<&Bound<'_, PyAny>>,
        pour_authorization: Option<&str>,
        parent: Option<String>,
        r#ref: Option<String>,
        relations: Option<&Bound<'_, PyAny>>,
        schema: &str,
    ) -> PyResult<Self> {
        let compose_variables = py_to_json(py, compose_variables)?;
        let compose_variables = compose_variables
            .as_object()
            .cloned()
            .ok_or_else(|| request_error(py, "compose_variables must be a string-keyed mapping"))?;
        let pour_authorization = pour_authorization
            .map(PourAuthorization::try_from)
            .transpose()
            .map_err(|error| rust_error_to_pyerr(py, &error))?;
        let operation = operation_from_str(py, operation)?;
        let formula_name = formula_name
            .map(|name| sc_composer_beads::FormulaName::for_operation(operation, name))
            .transpose()
            .map_err(|error| rust_error_to_pyerr(py, &error))?
            .flatten();
        Ok(Self {
            inner: BeadComposeRequest {
                allowed_roots: Vec::new(),
                schema: schema.to_owned(),
                operation,
                working_directory: coerce_path(py, working_directory, "working_directory")?,
                template: coerce_path(py, template, "template")?,
                rendered_formula: coerce_path(py, rendered_formula, "rendered_formula")?,
                compose_variables,
                formula_name,
                bead_variables: parse_bead_variables(py, bead_variables)?,
                bd_executable: bd_executable
                    .map(|value| coerce_path(py, value, "bd_executable"))
                    .transpose()?,
                pour_authorization,
                parent: parent
                    .map(sc_composer_beads::BeadId::new)
                    .transpose()
                    .map_err(|error| rust_error_to_pyerr(py, &error))?,
                ref_: r#ref
                    .map(sc_composer_beads::GraphRef::new)
                    .transpose()
                    .map_err(|error| rust_error_to_pyerr(py, &error))?,
                relations: relations
                    .map(|value| {
                        py_to_json(py, value).and_then(|value| {
                            sc_composer_beads::parse_relations(value)
                                .map_err(|error| rust_error_to_pyerr(py, &error))
                        })
                    })
                    .transpose()?
                    .unwrap_or_default(),
            },
        })
    }

    #[getter]
    fn schema(&self) -> String {
        self.inner.schema.clone()
    }

    #[getter]
    fn operation(&self) -> &'static str {
        self.inner.operation.as_str()
    }

    #[getter]
    fn working_directory(&self) -> String {
        self.inner.working_directory.display().to_string()
    }

    #[getter]
    fn template(&self) -> String {
        self.inner.template.display().to_string()
    }

    #[getter]
    fn rendered_formula(&self) -> String {
        self.inner.rendered_formula.display().to_string()
    }

    #[getter]
    fn compose_variables(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &Value::Object(self.inner.compose_variables.clone()))
    }

    #[getter]
    fn formula_name(&self) -> Option<String> {
        self.inner.formula_name.as_ref().map(ToString::to_string)
    }

    #[getter]
    fn bead_variables(&self) -> BTreeMap<String, String> {
        self.inner.bead_variables.clone()
    }

    #[getter]
    fn bd_executable(&self) -> Option<String> {
        self.inner
            .bd_executable
            .as_ref()
            .map(|path| path.display().to_string())
    }

    #[getter]
    fn pour_authorization(&self) -> Option<&'static str> {
        self.inner.pour_authorization.map(PourAuthorization::as_str)
    }

    #[getter]
    fn parent(&self) -> Option<String> {
        self.inner.parent.as_ref().map(ToString::to_string)
    }

    #[getter]
    fn r#ref(&self) -> Option<String> {
        self.inner.ref_.as_ref().map(ToString::to_string)
    }

    #[getter]
    fn relations(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let relations = serde_json::to_value(&self.inner.relations)
            .map_err(|error| output_serialization_error(py, error.to_string()))?;
        json_to_py(py, &relations)
    }
}

fn apply_config(py: Python<'_>, request: &mut BeadComposeRequest) -> PyResult<()> {
    let (allowed_roots, bd_executable) = load_execution_config(py, &request.working_directory)?;
    request.allowed_roots.extend(allowed_roots);
    if request.bd_executable.is_none() {
        request.bd_executable = bd_executable;
    }
    Ok(())
}

fn load_execution_config(
    py: Python<'_>,
    working_directory: &Path,
) -> PyResult<(Vec<PathBuf>, Option<PathBuf>)> {
    let Ok(root) = working_directory.canonicalize() else {
        return Ok((Vec::new(), None));
    };
    let settings = sc_compose_config::load(&sc_compose_config::LoadContext::from_process(root));
    let warnings = py.import("warnings")?;
    for warning in &settings.warnings {
        warnings.call_method1("warn", (format!("{}: {warning:?}", warning.code()),))?;
    }
    Ok((
        settings
            .allowed_roots
            .into_iter()
            .map(|root| root.path)
            .collect(),
        settings.bd_executable.map(|path| path.value),
    ))
}

#[pyfunction]
fn load_allowed_roots(py: Python<'_>, start: &Bound<'_, PyAny>) -> PyResult<PyEffectiveRoots> {
    let start = coerce_path(py, start, "start")?;
    let start = start.canonicalize().map_err(|error| {
        request_error(
            py,
            format!("failed to resolve configuration workspace root: {error}"),
        )
    })?;
    let settings = sc_compose_config::load(&sc_compose_config::LoadContext::from_process(start));
    Ok(PyEffectiveRoots {
        roots: settings.allowed_roots,
        warnings: settings.warnings,
    })
}

mod direct;

fn execute_with_operation(
    py: Python<'_>,
    request: &PyBeadComposeRequest,
    operation: Option<BeadOperation>,
    render_by: &str,
    strict: bool,
) -> PyResult<PyBeadComposeReceipt> {
    let render_by = match render_by {
        "sc-compose" => BeadRenderBy::ScCompose,
        "bd" => BeadRenderBy::Bd,
        _ => return Err(request_error(py, "render_by must be sc-compose or bd")),
    };
    let options = BeadExecutionOptions { render_by, strict };
    let mut request = request.inner.clone();
    apply_config(py, &mut request)?;
    if let Some(operation) = operation {
        request.operation = operation;
    }
    let receipt = py
        .detach(|| execute_bead_request_with_options(&request, &options))
        .map_err(|error_kind| rust_error_to_pyerr(py, &error_kind))?;
    PyBeadComposeReceipt::from_rust(py, receipt)
}

fn execute_revision(
    py: Python<'_>,
    request: &PyBeadComposeRequest,
    operation: BeadOperation,
    render_by: &str,
    strict: bool,
    root: Option<&str>,
    allow_uncommitted: bool,
) -> PyResult<PyBeadComposeReceipt> {
    let render_by = match render_by {
        "sc-compose" => BeadRenderBy::ScCompose,
        "bd" => BeadRenderBy::Bd,
        _ => return Err(request_error(py, "render_by must be sc-compose or bd")),
    };
    let mut inner = request.inner.clone();
    inner.operation = operation;
    let root = root
        .map(BeadId::new)
        .transpose()
        .map_err(|error| rust_error_to_pyerr(py, &error))?;
    let Some(revision) = revision_options_for_request(&mut inner, root, allow_uncommitted) else {
        return execute_with_operation(
            py,
            request,
            Some(operation),
            match render_by {
                BeadRenderBy::Bd => "bd",
                BeadRenderBy::ScCompose => "sc-compose",
            },
            strict,
        );
    };
    apply_config(py, &mut inner)?;
    let options = BeadExecutionOptions { render_by, strict };
    let receipt = py
        .detach(|| execute_graph_revision_with_options(&inner, &revision, &options))
        .map_err(|error| rust_error_to_pyerr(py, &error))?;
    PyBeadComposeReceipt::from_rust(py, receipt)
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn execute(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_revision(
        py,
        &request,
        request.inner.operation,
        render_by,
        strict,
        None,
        false,
    )
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn render(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_with_operation(py, &request, Some(BeadOperation::Render), render_by, strict)
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn validate(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_with_operation(
        py,
        &request,
        Some(BeadOperation::Validate),
        render_by,
        strict,
    )
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false, root=None))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn preview_pour(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
    root: Option<&str>,
) -> PyResult<PyBeadComposeReceipt> {
    execute_revision(
        py,
        &request,
        BeadOperation::PreviewPour,
        render_by,
        strict,
        root,
        false,
    )
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false, root=None, dry_run=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn pour(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
    root: Option<&str>,
    dry_run: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_revision(
        py,
        &request,
        if dry_run {
            BeadOperation::PreviewPour
        } else {
            BeadOperation::Pour
        },
        render_by,
        strict,
        root,
        false,
    )
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn preview_attach(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_with_operation(
        py,
        &request,
        Some(BeadOperation::PreviewAttach),
        render_by,
        strict,
    )
}
#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn attach(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_with_operation(py, &request, Some(BeadOperation::Attach), render_by, strict)
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false, root=None, dry_run=false, allow_uncommitted=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn repour(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
    root: Option<&str>,
    dry_run: bool,
    allow_uncommitted: bool,
) -> PyResult<PyBeadComposeReceipt> {
    let operation = if dry_run {
        BeadOperation::PreviewRepour
    } else {
        BeadOperation::Repour
    };
    execute_revision(
        py,
        &request,
        operation,
        render_by,
        strict,
        root,
        allow_uncommitted,
    )
}

#[pyfunction(signature = (request, *, render_by="sc-compose", strict=false, root=None, allow_uncommitted=false))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracts the Python-owned request through a PyRef argument."
)]
fn preview_repour(
    py: Python<'_>,
    request: PyRef<'_, PyBeadComposeRequest>,
    render_by: &str,
    strict: bool,
    root: Option<&str>,
    allow_uncommitted: bool,
) -> PyResult<PyBeadComposeReceipt> {
    execute_revision(
        py,
        &request,
        BeadOperation::PreviewRepour,
        render_by,
        strict,
        root,
        allow_uncommitted,
    )
}

#[pymodule]
#[pyo3(name = "_native")]
fn native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("BEADS_SCHEMA_V1", BEADS_SCHEMA_V1)?;
    module.add("BEADS_GRAPH_DIRTY", "BEADS_GRAPH_DIRTY")?;
    module.add("BEADS_GRAPH_DIRTY_UNKNOWN", "BEADS_GRAPH_DIRTY_UNKNOWN")?;
    module.add("BEADS_GRAPH_APPLY_PARTIAL", "BEADS_GRAPH_APPLY_PARTIAL")?;
    for &code in RustBeadComposeError::GRAPH_CODES {
        module.add(code, code)?;
    }
    module.add("BeadComposeError", bead_error_type(module.py())?)?;
    module.add_class::<PyBeadOperation>()?;
    module.add_class::<PyPourAuthorization>()?;
    module.add_class::<PyBeadStage>()?;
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
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use sc_composer_beads::BeadPourMode;
    use serde_json::json;

    /// A typed class that cannot be loaded is simulated with a controlled
    /// construction error; the fallback keeps code, stage and message.
    #[test]
    fn fallback_error_keeps_code_stage_and_message() {
        Python::initialize();
        Python::attach(|py| {
            let cause = pyo3::exceptions::PyImportError::new_err("helper import failed");
            let error = fallback_error(py, "BEADS_X", Some("request"), "bad request", &cause);
            let value = error.value(py);
            assert_eq!(value.get_type().name().unwrap(), "Exception");
            assert_eq!(
                value.getattr("code").unwrap().extract::<String>().unwrap(),
                "BEADS_X"
            );
            assert_eq!(
                value.getattr("stage").unwrap().extract::<String>().unwrap(),
                "request"
            );
            assert_eq!(
                value
                    .getattr("message")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "bad request"
            );
            let text = value.str().unwrap().to_string();
            assert!(text.starts_with("bad request [BEADS_X]"), "{text}");
            assert!(text.contains("helper import failed"), "{text}");

            let error = fallback_error(py, "BEADS_Y", None, "m", &cause);
            assert!(error.value(py).getattr("stage").unwrap().is_none());
        });
    }

    /// Both detail-bearing errors share one branch and keep their exact
    /// `details`; other errors carry none.
    #[test]
    fn typed_errors_keep_details_through_one_branch() {
        Python::initialize();
        Python::attach(|py| {
            let output = RustBeadComposeError::OutputPathInvalid {
                path: PathBuf::from("out.formula.toml"),
                rule: "must be inside".to_owned(),
            };
            let value = rust_error_to_pyerr(py, &output)
                .into_value(py)
                .into_bound(py);
            assert_eq!(value.get_type().name().unwrap(), "BeadComposeError");
            assert_eq!(
                value.getattr("code").unwrap().extract::<String>().unwrap(),
                output.code()
            );
            let details: BTreeMap<String, String> =
                value.getattr("details").unwrap().extract().unwrap();
            assert_eq!(
                details,
                BTreeMap::from([
                    ("field".to_owned(), "rendered_formula".to_owned()),
                    ("rule".to_owned(), "must be inside".to_owned()),
                    ("value".to_owned(), "out.formula.toml".to_owned()),
                ])
            );
            let plain = request_error(py, "bad").into_value(py).into_bound(py);
            assert!(plain.getattr("details").unwrap().is_none());
            assert_eq!(
                plain.getattr("stage").unwrap().extract::<String>().unwrap(),
                REQUEST_STAGE
            );
        });
    }

    #[test]
    fn output_serialization_code_is_registered() {
        assert!(
            include_str!("../../../docs/error-code-registry.md")
                .contains(RustBeadComposeError::OUTPUT_SERIALIZATION_FAILED_CODE)
        );
        assert_eq!(OUTPUT_STAGE, "output");
    }

    #[test]
    fn pour_mode_as_str_matches_contract_wire_values() {
        for (mode, expected) in [
            (BeadPourMode::Registry, "registry"),
            (BeadPourMode::Graph, "graph"),
        ] {
            let serde_value = serde_json::to_value(mode).expect("pour mode serializes");
            assert_eq!(
                mode.as_str(),
                serde_value
                    .as_str()
                    .expect("pour mode serializes as a string")
            );
            assert_eq!(serde_value.as_str(), Some(expected));
        }
    }

    fn temporary_root() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock must be after the Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("sc-composer-beads-python-{nonce}"))
    }

    #[test]
    fn adapter_matches_the_in_process_rust_render_receipt() {
        let root = temporary_root();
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
            working_directory: root.clone(),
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
            relations: Vec::new(),
        };

        let rust_receipt = execute_bead_request(&request).expect("direct Rust render must succeed");
        Python::initialize();
        Python::attach(|py| {
            let python_receipt = execute_with_operation(
                py,
                &PyBeadComposeRequest {
                    inner: request.clone(),
                },
                Some(BeadOperation::Render),
                "sc-compose",
                false,
            )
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
