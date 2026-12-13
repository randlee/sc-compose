//! Typed Python adapter for the versioned `sc-composer-beads` contract.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyTuple, PyType};
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeError as RustBeadComposeError, BeadComposeReceipt,
    BeadComposeRequest, BeadDiagnostic, BeadErrorClass, BeadExecution, BeadExecutionOptions,
    BeadId, BeadOperation, BeadOutcome, BeadRenderBy, BeadStage, BeadStageOutcome,
    BeadStageReceipt, PourAuthorization, execute, revision_options_for_request,
};
use serde::Deserialize;
use serde_json::Value;

const REQUEST_STAGE: &str = "request";
const RECEIPT_STAGE: &str = "receipt";
const OUTPUT_STAGE: &str = "output";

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
    match bead_error_type(py) {
        Ok(class) => PyErr::from_type(
            class,
            (code.into(), message.into(), stage.map(str::to_owned)),
        ),
        Err(construction_error) => construction_error,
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

fn rust_error_stage(error_kind: &RustBeadComposeError) -> Option<&'static str> {
    error_kind
        .stage()
        .map(BeadStage::as_str)
        .or_else(|| (error_kind.class() == BeadErrorClass::Request).then_some(REQUEST_STAGE))
}

fn rust_error_to_pyerr(py: Python<'_>, error_kind: &RustBeadComposeError) -> PyErr {
    rust_error_to_pyerr_with_roots(py, error_kind, "")
}

fn rust_error_to_pyerr_with_roots(
    py: Python<'_>,
    error_kind: &RustBeadComposeError,
    roots_description: &str,
) -> PyErr {
    let message = match error_kind {
        RustBeadComposeError::TemplateOutsideWorkingDirectory { .. }
            if !roots_description.is_empty() =>
        {
            format!("{error_kind}{roots_description}")
        }
        _ => error_kind.to_string(),
    };
    let envelope = BeadDiagnostic::graph_id_invalid(error_kind)
        .map_or_else(|| serde_json::to_value(error_kind), serde_json::to_value);
    let error = error(
        py,
        error_kind.code(),
        rust_error_stage(error_kind),
        &message,
    );
    let Ok(envelope) = envelope else {
        return error;
    };
    let value = error.value(py);
    let details = match envelope.get("details").filter(|details| !details.is_null()) {
        Some(details) => match json_to_py(py, details) {
            Ok(details) => details,
            Err(error) => return error,
        },
        None => py.None(),
    };
    if let Err(error) = value.setattr("_details", details) {
        return error;
    }
    if let Err(error) = value.setattr(
        "_recovery",
        envelope.get("recovery").and_then(Value::as_str),
    ) {
        return error;
    }
    error
}

fn py_to_json(py: Python<'_>, value: &Bound<'_, PyAny>, field: &str) -> PyResult<Value> {
    // Validate the supported Python values and preserve the field-specific
    // diagnostics before serializing. Container subclasses can expose a
    // different sequence to Python's JSON encoder than a native PyList walk
    // sees, so the serialized payload itself must be depth-checked as well.
    py_to_json_at_depth(py, value, field, 0)?;

    let json = py
        .import("json")
        .map_err(|error| request_error(py, error.to_string()))?;
    let options = PyDict::new(py);
    options.set_item("allow_nan", false)?;
    let serialized = json
        .call_method("dumps", (value,), Some(&options))
        .map_err(|error| request_error(py, error.to_string()))?
        .extract::<String>()
        .map_err(|error| request_error(py, error.to_string()))?;
    check_json_nesting(py, &serialized, field)?;

    let mut parser = serde_json::Deserializer::from_str(&serialized);
    // The serialized payload is already bounded above, so parsing it without
    // serde_json's smaller default recursion limit preserves the 128-level
    // contract without exposing unbounded nesting to the parser.
    parser.disable_recursion_limit();
    Value::deserialize(&mut parser)
        .and_then(|value| parser.end().map(|()| value))
        .map_err(|error| request_error(py, error.to_string()))
}

fn check_json_nesting(py: Python<'_>, serialized: &str, field: &str) -> PyResult<()> {
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;

    for character in serialized.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
            continue;
        }

        match character {
            '"' => in_string = true,
            '{' | '[' => {
                depth += 1;
                if depth > 128 {
                    return Err(request_error(
                        py,
                        format!("{field} exceeds maximum nesting depth of 128"),
                    ));
                }
            }
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }

    Ok(())
}

fn py_to_json_at_depth(
    py: Python<'_>,
    value: &Bound<'_, PyAny>,
    field: &str,
    depth: usize,
) -> PyResult<Value> {
    if depth > 128 {
        return Err(request_error(
            py,
            format!("{field} exceeds maximum nesting depth of 128"),
        ));
    }
    if value.is_none() {
        return Ok(Value::Null);
    }
    if value.is_instance_of::<PyBool>() {
        return Ok(Value::Bool(value.extract()?));
    }
    if value.is_instance_of::<PyInt>() {
        return value
            .extract::<i64>()
            .map(|number| Value::Number(number.into()))
            .or_else(|_| {
                value
                    .extract::<u64>()
                    .map(|number| Value::Number(number.into()))
            })
            .map_err(|_error| {
                request_error(
                    py,
                    format!("{field} integer values must fit in signed or unsigned 64-bit range"),
                )
            });
    }
    if value.is_instance_of::<PyFloat>() {
        let number = serde_json::Number::from_f64(value.extract()?).ok_or_else(|| {
            request_error(py, format!("{field} floating-point values must be finite"))
        })?;
        return Ok(Value::Number(number));
    }
    if let Ok(string) = value.extract::<String>() {
        return Ok(Value::String(string));
    }
    if let Ok(items) = value.cast::<PyDict>() {
        let mut object = serde_json::Map::new();
        for (key, item) in items.iter() {
            let key = key.extract::<String>().map_err(|_error| {
                request_error(py, format!("{field} object keys must be strings"))
            })?;
            object.insert(key, py_to_json_at_depth(py, &item, field, depth + 1)?);
        }
        return Ok(Value::Object(object));
    }
    if let Ok(items) = value.cast::<PyList>() {
        return items
            .iter()
            .map(|item| py_to_json_at_depth(py, &item, field, depth + 1))
            .collect::<PyResult<Vec<_>>>()
            .map(Value::Array);
    }
    if let Ok(items) = value.cast::<PyTuple>() {
        return items
            .iter()
            .map(|item| py_to_json_at_depth(py, &item, field, depth + 1))
            .collect::<PyResult<Vec<_>>>()
            .map(Value::Array);
    }
    Err(request_error(
        py,
        format!(
            "{field} has unsupported Python value type {}",
            value.get_type().name()?
        ),
    ))
}

fn json_to_py<T: serde::Serialize + ?Sized>(py: Python<'_>, value: &T) -> PyResult<Py<PyAny>> {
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
    serde_json::from_value(Value::String(value.to_owned()))
        .map_err(|error| request_error(py, format!("operation: {error}")))
}

fn parse_bead_variables(
    py: Python<'_>,
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<BTreeMap<String, String>> {
    Ok(value
        .map(|value| {
            value
                .extract::<BTreeMap<String, String>>()
                .map_err(|error| request_error(py, format!("bead_variables: {error}")))
        })
        .transpose()?
        .unwrap_or_default())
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
    inner: BeadComposeReceipt,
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
        Ok(Self { inner: receipt })
    }

    /// Return the canonical Rust receipt JSON as Python JSON data.
    fn to_json(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &self.inner)
    }

    #[getter]
    fn schema(&self) -> &str {
        &self.inner.schema
    }

    #[getter]
    fn operation(&self) -> &'static str {
        self.inner.operation.as_str()
    }

    #[getter]
    fn rendered_formula(&self) -> String {
        self.inner.rendered_formula.display().to_string()
    }

    #[getter]
    fn stages(&self) -> Vec<PyBeadStageReceipt> {
        self.inner.stages.iter().map(stage_receipt).collect()
    }

    #[getter]
    fn outcome(&self) -> PyBeadOutcome {
        outcome(&self.inner.outcome)
    }

    #[getter]
    fn pour_mode(&self) -> Option<&'static str> {
        self.inner
            .pour_mode
            .map(sc_composer_beads::BeadPourMode::as_str)
    }

    #[getter]
    fn graph(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.inner
            .graph
            .as_ref()
            .map(|graph| json_to_py(py, graph))
            .transpose()
    }

    /// Edges to repair after a `BEADS_GRAPH_EDGE_MISSING` refusal, each a
    /// `{"from", "to", "type"}` mapping; empty otherwise.
    #[getter]
    fn missing_edges(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &self.inner.missing_edges)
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
    PyBeadOutcome {
        kind: inner.as_str().to_owned(),
        code: match inner {
            BeadOutcome::Refused { code } | BeadOutcome::Failed { code } => Some(code.clone()),
            _ => None,
        },
    }
}

#[pyclass(name = "BeadComposeRequest")]
#[derive(Clone, Debug)]
struct PyBeadComposeRequest {
    inner: BeadComposeRequest,
    roots_description: String,
}

fn configured_paths(
    py: Python<'_>,
    working_directory: &std::path::Path,
    allowed_roots: Option<Vec<PathBuf>>,
    bd_executable: Option<PathBuf>,
) -> PyResult<(Vec<PathBuf>, Option<PathBuf>, String)> {
    let environment = sc_compose_config::Environment::from_process().map_err(|error| {
        pyo3::exceptions::PyOSError::new_err(format!(
            "failed to determine current directory: {error}"
        ))
    })?;
    let settings = sc_compose_config::load(working_directory, &environment);
    for warning in &settings.warnings {
        py.import("warnings")?.call_method1("warn", (warning,))?;
    }
    let mut roots_description = settings.roots.describe();
    let mut roots = allowed_roots.unwrap_or_default();
    roots.extend(settings.roots.paths());
    roots_description.push_str("\nEffective roots:");
    for root in std::iter::once(working_directory).chain(roots.iter().map(PathBuf::as_path)) {
        if let Ok(root) = std::fs::canonicalize(root)
            && root.is_dir()
        {
            roots_description.push_str("\n  ");
            roots_description.push_str(&root.display().to_string());
        }
    }
    let bd_executable = bd_executable.or(settings.bd_executable);
    Ok((roots, bd_executable, roots_description))
}

#[pymethods]
impl PyBeadComposeRequest {
    #[new]
    #[pyo3(signature = (working_directory, template, rendered_formula, compose_variables, *, operation=BeadOperation::Render.as_str(), formula_name=None, bead_variables=None, bd_executable=None, allowed_roots=None, pour_authorization=None, parent=None, r#ref=None, relations=None, schema=BEADS_SCHEMA_V1))]
    #[allow(
        clippy::too_many_arguments,
        reason = "The Python constructor mirrors the complete versioned Rust request contract."
    )]
    fn new(
        py: Python<'_>,
        working_directory: PathBuf,
        template: PathBuf,
        rendered_formula: PathBuf,
        compose_variables: &Bound<'_, PyAny>,
        operation: &str,
        formula_name: Option<String>,
        bead_variables: Option<&Bound<'_, PyAny>>,
        bd_executable: Option<PathBuf>,
        allowed_roots: Option<Vec<PathBuf>>,
        pour_authorization: Option<&str>,
        parent: Option<String>,
        r#ref: Option<String>,
        relations: Option<&Bound<'_, PyAny>>,
        schema: &str,
    ) -> PyResult<Self> {
        let compose_variables = py_to_json(py, compose_variables, "compose_variables")?;
        let compose_variables = compose_variables
            .as_object()
            .cloned()
            .ok_or_else(|| request_error(py, "compose_variables must be a string-keyed mapping"))?;
        let pour_authorization = pour_authorization
            .map(PourAuthorization::try_from)
            .transpose()
            .map_err(|error| rust_error_to_pyerr(py, &error))?;
        let operation = operation_from_str(py, operation)?;
        let (roots, bd_executable, roots_description) =
            configured_paths(py, &working_directory, allowed_roots, bd_executable)?;
        let formula_name = formula_name
            .map(|name| sc_composer_beads::FormulaName::for_operation(operation, name))
            .transpose()
            .map_err(|error| rust_error_to_pyerr(py, &error))?
            .flatten();
        Ok(Self {
            roots_description,
            inner: BeadComposeRequest {
                schema: schema.to_owned(),
                operation,
                working_directory,
                allowed_roots: roots,
                template,
                rendered_formula,
                compose_variables,
                formula_name,
                bead_variables: parse_bead_variables(py, bead_variables)?,
                bd_executable,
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
                        py_to_json(py, value, "relations").and_then(|value| {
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
        json_to_py(py, &self.inner.compose_variables)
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
        json_to_py(py, &self.inner.relations)
    }
}

fn run(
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
    let revision = revision_options_for_request(&mut inner, root, allow_uncommitted);
    let options = BeadExecutionOptions { render_by, strict };
    let receipt = py
        .detach(|| {
            execute(
                &inner,
                BeadExecution {
                    options,
                    revision,
                    ..BeadExecution::default()
                },
            )
        })
        .map_err(|error| rust_error_to_pyerr_with_roots(py, &error, &request.roots_description))?;
    Ok(PyBeadComposeReceipt { inner: receipt })
}

mod py_operations {
    #![allow(
        clippy::needless_pass_by_value,
        reason = "PyO3 extracts each Python-owned request through a PyRef argument."
    )]

    use super::{BeadOperation, PyBeadComposeReceipt, PyBeadComposeRequest, run};
    use pyo3::prelude::{PyRef, PyResult, Python, pyfunction};

    macro_rules! rootless_operation {
        ($name:ident, $operation:expr) => {
            #[pyfunction(signature = (request, *, render_by="sc-compose", strict=false))]
            pub(super) fn $name(
                py: Python<'_>,
                request: PyRef<'_, PyBeadComposeRequest>,
                render_by: &str,
                strict: bool,
            ) -> PyResult<PyBeadComposeReceipt> {
                run(
                    py,
                    &request,
                    ($operation)(&*request),
                    render_by,
                    strict,
                    None,
                    false,
                )
            }
        };
    }

    rootless_operation!(execute, |request: &PyBeadComposeRequest| request
        .inner
        .operation);
    rootless_operation!(render, |_: &PyBeadComposeRequest| { BeadOperation::Render });
    rootless_operation!(validate, |_: &PyBeadComposeRequest| {
        BeadOperation::Validate
    });

    #[pyfunction(signature = (request, *, render_by="sc-compose", strict=false, root=None))]
    pub(super) fn preview_pour(
        py: Python<'_>,
        request: PyRef<'_, PyBeadComposeRequest>,
        render_by: &str,
        strict: bool,
        root: Option<&str>,
    ) -> PyResult<PyBeadComposeReceipt> {
        run(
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
    pub(super) fn pour(
        py: Python<'_>,
        request: PyRef<'_, PyBeadComposeRequest>,
        render_by: &str,
        strict: bool,
        root: Option<&str>,
        dry_run: bool,
    ) -> PyResult<PyBeadComposeReceipt> {
        run(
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

    rootless_operation!(preview_attach, |_: &PyBeadComposeRequest| {
        BeadOperation::PreviewAttach
    });
    rootless_operation!(attach, |_: &PyBeadComposeRequest| { BeadOperation::Attach });

    #[pyfunction(signature = (request, *, render_by="sc-compose", strict=false, root=None, dry_run=false, allow_uncommitted=false))]
    pub(super) fn repour(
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
        run(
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
    pub(super) fn preview_repour(
        py: Python<'_>,
        request: PyRef<'_, PyBeadComposeRequest>,
        render_by: &str,
        strict: bool,
        root: Option<&str>,
        allow_uncommitted: bool,
    ) -> PyResult<PyBeadComposeReceipt> {
        run(
            py,
            &request,
            BeadOperation::PreviewRepour,
            render_by,
            strict,
            root,
            allow_uncommitted,
        )
    }
}

#[pymodule]
#[pyo3(name = "_native")]
fn native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("BEADS_SCHEMA_V1", BEADS_SCHEMA_V1)?;
    for &code in &[
        RustBeadComposeError::GRAPH_DIRTY_CODE,
        RustBeadComposeError::GRAPH_DIRTY_UNKNOWN_CODE,
        RustBeadComposeError::GRAPH_APPLY_PARTIAL_CODE,
    ] {
        module.add(code, code)?;
    }
    for &code in RustBeadComposeError::GRAPH_CODES {
        module.add(code, code)?;
    }
    module.add("BeadComposeError", bead_error_type(module.py())?)?;
    module.add_class::<PyBeadOperation>()?;
    module.add_class::<PyPourAuthorization>()?;
    module.add_class::<PyBeadStage>()?;
    for (class_name, wire_names) in [
        ("BeadOperation", BeadOperation::ALL),
        ("BeadStage", BeadStage::ALL),
    ] {
        let enum_class = module.getattr(class_name)?;
        for &wire_name in wire_names {
            enum_class.setattr(wire_name.to_ascii_uppercase(), wire_name)?;
        }
    }
    module.add_class::<PyBeadStageOutcome>()?;
    module.add_class::<PyBeadOutcome>()?;
    module.add_class::<PyBeadStageReceipt>()?;
    module.add_class::<PyBeadComposeReceipt>()?;
    module.add_class::<PyBeadComposeRequest>()?;
    module.add_function(wrap_pyfunction!(py_operations::execute, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::render, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::validate, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::preview_pour, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::pour, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::preview_attach, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::attach, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::repour, module)?)?;
    module.add_function(wrap_pyfunction!(py_operations::preview_repour, module)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use sc_composer_beads::{
        BeadPourMode, GraphConflictReason, GraphDependencyType, GraphIdField, MissingEdge,
    };
    use serde_json::json;

    fn assert_python_error_envelope(py: Python<'_>, error: &RustBeadComposeError) {
        let envelope = BeadDiagnostic::graph_id_invalid(error)
            .map_or_else(|| serde_json::to_value(error), serde_json::to_value)
            .unwrap();
        let value = rust_error_to_pyerr(py, error).into_value(py).into_bound(py);
        let details = value.getattr("_details").unwrap();
        let details = py_to_json(py, &details, "details").unwrap();
        assert_eq!(details, envelope["details"]);
        assert_eq!(
            value
                .getattr("_recovery")
                .unwrap()
                .extract::<Option<String>>()
                .unwrap(),
            envelope
                .get("recovery")
                .and_then(Value::as_str)
                .map(str::to_owned)
        );
    }

    /// Every core error in F1 uses the serialized diagnostic; graph-id
    /// refusals use the canonical rule-bearing diagnostic.
    #[test]
    fn rust_errors_keep_core_details_and_recovery_in_python() {
        Python::initialize();
        Python::attach(|py| {
            let parent = BeadId::new("proj-1").unwrap();
            let child = BeadId::new("proj-1.ref-build").unwrap();
            let blocks = GraphDependencyType::try_from("blocks".to_owned()).unwrap();
            let validates = GraphDependencyType::try_from("validates".to_owned()).unwrap();
            let errors = [
                RustBeadComposeError::GraphApplyUnconfirmed {
                    command: vec!["bd".to_owned(), "create".to_owned(), "--graph".to_owned()],
                    cause: "response is missing ids".to_owned(),
                    ids: vec![parent.clone()],
                },
                RustBeadComposeError::GraphApplyFailed {
                    command: vec!["bd".to_owned(), "create".to_owned()],
                    status: Some(1),
                    cause: "injected apply failure".to_owned(),
                },
                RustBeadComposeError::GraphReadFailed {
                    command: vec!["bd".to_owned(), "show".to_owned()],
                    status: Some(1),
                    cause: "injected read failure".to_owned(),
                },
                RustBeadComposeError::GraphEdgeMissing {
                    edges: vec![MissingEdge {
                        from: child.clone(),
                        to: parent.clone(),
                        kind: blocks.clone(),
                    }],
                },
                RustBeadComposeError::GraphEdgeConflict {
                    from: child,
                    to: parent.clone(),
                    existing: blocks,
                    requested: validates,
                },
                RustBeadComposeError::GraphConflict {
                    id: parent,
                    reason: GraphConflictReason::NotOwned,
                },
                RustBeadComposeError::GraphIdInvalid {
                    field: GraphIdField::Ref,
                    value: "bad.ref".to_owned(),
                },
                RustBeadComposeError::OutputPathInvalid {
                    path: PathBuf::from("out.formula.toml"),
                    rule: "must be inside".to_owned(),
                },
            ];
            for error in &errors {
                assert_python_error_envelope(py, error);
            }
            let plain = request_error(py, "bad").into_value(py).into_bound(py);
            assert!(plain.getattr("details").unwrap().is_none());
            assert_eq!(
                plain.getattr("stage").unwrap().extract::<String>().unwrap(),
                REQUEST_STAGE
            );
        });
    }

    #[test]
    fn execution_error_without_stage_remains_unstaged() {
        Python::initialize();
        Python::attach(|py| {
            let graph_read_error = RustBeadComposeError::GraphReadFailed {
                command: vec!["show".to_owned(), "--json".to_owned()],
                status: Some(1),
                cause: "injected graph read failure".to_owned(),
            };
            let value = rust_error_to_pyerr(py, &graph_read_error)
                .into_value(py)
                .into_bound(py);

            assert_eq!(
                value.getattr("code").unwrap().extract::<String>().unwrap(),
                graph_read_error.code()
            );
            assert!(value.getattr("stage").unwrap().is_none());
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
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../crates/sc-composer-beads/tests/fixtures/beads/toml-workflow.formula.toml.j2",
        );
        fs::copy(fixture, &template).expect("canonical Beads fixture must be copied");

        let request = BeadComposeRequest {
            schema: BEADS_SCHEMA_V1.to_owned(),
            operation: BeadOperation::Render,
            working_directory: root.clone(),
            allowed_roots: Vec::new(),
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

        let rust_receipt =
            execute(&request, BeadExecution::default()).expect("direct Rust render must succeed");
        Python::initialize();
        Python::attach(|py| {
            let python_receipt = run(
                py,
                &PyBeadComposeRequest {
                    inner: request.clone(),
                    roots_description: String::new(),
                },
                BeadOperation::Render,
                "sc-compose",
                false,
                None,
                false,
            )
            .expect("Python adapter render must succeed");

            assert_eq!(python_receipt.schema(), rust_receipt.schema);
            assert_eq!(python_receipt.operation(), rust_receipt.operation.as_str());
            assert_eq!(
                python_receipt.rendered_formula(),
                rust_receipt.rendered_formula.display().to_string()
            );
            assert_eq!(python_receipt.stages().len(), rust_receipt.stages.len());
            assert_eq!(python_receipt.outcome().kind, "succeeded");
        });

        fs::remove_dir_all(root).expect("test workspace must be removed");
    }
}
