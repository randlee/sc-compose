use std::ffi::CString;

use crate::exception_table::{self, EXCEPTION_NAMES};
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyType;
use sc_composer::{ComposeError, ExtractionDiagnostic, hints};

pub(crate) fn serde_failure(
    what: &str,
) -> impl FnOnce(serde_json::Error) -> crate::convert::Fail + '_ {
    move |source| sc_error::Error::internal(what).with_source(source).into()
}

/// The canonical Rust error as a frozen Python value, alongside legacy exceptions until .8.4.
#[pyclass(name = "ScError", module = "sc_compose", frozen)]
pub(crate) struct PyScError {
    inner: sc_error::Error,
    parsed: std::sync::OnceLock<serde_json::Value>,
}
impl From<sc_error::Error> for PyScError {
    fn from(inner: sc_error::Error) -> Self {
        Self {
            inner,
            parsed: std::sync::OnceLock::new(),
        }
    }
}
impl PyScError {
    fn document(&self) -> &serde_json::Value {
        self.parsed.get_or_init(|| {
            serde_json::from_str(&self.inner.to_json()).expect("sc-error emits valid JSON")
        })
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
    fn message(&self) -> &str {
        self.inner.message()
    }
    #[getter]
    fn details(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        crate::convert::json_to_py(py, &self.document()["details"])
    }
    #[getter]
    fn hints(&self) -> Vec<String> {
        self.inner.fields().hints
    }
    #[getter]
    fn cause(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        crate::convert::json_to_py(py, &self.document()["cause"])
    }
    fn to_json(&self) -> String {
        self.inner.to_json()
    }
    fn __str__(&self) -> &str {
        self.message()
    }
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let message: String = pyo3::types::PyString::new(py, self.message())
            .repr()?
            .extract()?;
        Ok(format!(
            "ScError(code='{}', message={message})",
            self.code()
        ))
    }
}

/// One boundary converts an owned success or canonical failure and catches body panics.
pub(crate) fn guard<T>(
    body: impl FnOnce() -> Result<T, crate::convert::Fail>,
) -> PyResult<Py<PyAny>>
where
    T: for<'py> IntoPyObject<'py>,
{
    use crate::convert::Fail;
    use pyo3::IntoPyObjectExt as _;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body))
        .unwrap_or_else(|payload| Err(sc_error::Error::from_panic(&*payload).into()));
    Python::attach(|py| match result {
        Ok(value) => value.into_py_any(py),
        Err(Fail::Error(error)) => Py::new(py, PyScError::from(error)).map(Py::into_any),
        Err(Fail::Raise(error)) => Err(error),
    })
}

macro_rules! outcome_fns {
    ($($(#[$attribute:meta])* $visibility:vis fn $name:ident($($args:tt)*) -> $value:ty $body:block)*) => {
        $(
            $(#[$attribute])*
            $visibility fn $name($($args)*) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
                $crate::errors::guard(|| -> Result<$value, $crate::convert::Fail> { $body })
            }
        )*
    };
}
pub(crate) use outcome_fns;

#[derive(Default)]
struct ExceptionDetails {
    recovery_hints: Vec<String>,
    diagnostic_kind: Option<String>,
    diagnostic_message: Option<String>,
    diagnostic_occurrence: Option<usize>,
}

impl ExceptionDetails {
    fn with_hints(hints: &[sc_composer::RecoveryHint]) -> Self {
        Self {
            recovery_hints: hints.iter().map(ToString::to_string).collect(),
            ..Self::default()
        }
    }
}

/// The six exception classes in `EXCEPTION_NAMES` order, resolved together so
/// installation is all-or-nothing: a failure while loading any class caches
/// nothing and the next call retries from scratch.
struct ExceptionTypes {
    classes: Vec<Py<PyType>>,
}

static EXCEPTION_TYPES: PyOnceLock<ExceptionTypes> = PyOnceLock::new();

/// Python source of the classes, kept as a real file so it is reviewed and
/// linted as Python.
const EXCEPTION_HELPERS: &str = include_str!("exceptions.py");

impl ExceptionTypes {
    fn get(py: Python<'_>) -> PyResult<&Self> {
        EXCEPTION_TYPES.get_or_try_init(py, || Self::load(py))
    }

    fn load(py: Python<'_>) -> PyResult<Self> {
        let source = CString::new(EXCEPTION_HELPERS)
            .map_err(|error| PyException::new_err(format!("exception helper source: {error}")))?;
        let helpers = PyModule::from_code(
            py,
            &source,
            c"<sc-compose-exceptions>",
            c"sc_compose._native_exception_helpers",
        )?;
        let classes = EXCEPTION_NAMES
            .iter()
            .map(|name| Ok(helpers.getattr(name)?.cast_into::<PyType>()?.unbind()))
            .collect::<PyResult<_>>()?;
        Ok(Self { classes })
    }

    /// The Python class raised for an error class; `Notice` is the base.
    fn for_class(&self, class: sc_error::Class) -> PyResult<&Py<PyType>> {
        let name = exception_table::CLASS_EXCEPTION
            .iter()
            .find_map(|(candidate, name)| (*candidate == class).then_some(*name))
            .unwrap_or(exception_table::BASE);
        self.named()
            .find_map(|(candidate, class)| (candidate == name).then_some(class))
            .ok_or_else(|| PyException::new_err(format!("missing exception class {name}")))
    }

    /// Public module names paired with their classes, in registration order.
    fn named(&self) -> impl Iterator<Item = (&'static str, &Py<PyType>)> {
        EXCEPTION_NAMES.into_iter().zip(&self.classes)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    for (name, class) in ExceptionTypes::get(py)?.named() {
        module.add(name, class.bind(py))?;
    }
    Ok(())
}

/// Raise any failure as the Python class of its family: the one builder. Message, code, hints,
/// extraction diagnostic and cause all come from the error; nothing is re-formatted.
pub(crate) fn compose_error_to_pyerr(error: impl Into<ComposeError>) -> PyErr {
    let error = error.into();
    let diagnostic = error.detail::<ExtractionDiagnostic>();
    let details = ExceptionDetails {
        diagnostic_kind: diagnostic.map(|diagnostic| crate::wire::enum_string(diagnostic.kind)),
        diagnostic_message: diagnostic.map(|diagnostic| diagnostic.message.clone()),
        diagnostic_occurrence: diagnostic
            .and_then(|diagnostic| diagnostic.occurrence.map(|index| index.0)),
        ..ExceptionDetails::with_hints(&hints(&error))
    };
    let py_error = exception_with_details(
        error.class(),
        error.message(),
        Some(error.code().wire()),
        details,
    );
    attach_error_source(py_error, std::error::Error::source(&error))
}

fn exception_with_details(
    class: sc_error::Class,
    message: &str,
    code: Option<&str>,
    details: ExceptionDetails,
) -> PyErr {
    Python::attach(|py| {
        ExceptionTypes::get(py)
            .and_then(|types| {
                types.for_class(class)?.bind(py).call1((
                    message,
                    code.map(str::to_owned),
                    details.recovery_hints,
                    details.diagnostic_kind,
                    details.diagnostic_message,
                    details.diagnostic_occurrence,
                ))
            })
            .map_or_else(
                |construction_error| fallback_exception(py, message, code, &construction_error),
                |instance| PyErr::from_value(instance.into_any()),
            )
    })
}

/// The adapter's one fallback when a typed class cannot be loaded or
/// constructed: a plain `Exception` that still carries the stable `code` and
/// `message` as attributes and in its text, with the construction failure.
fn fallback_exception(
    py: Python<'_>,
    message: &str,
    code: Option<&str>,
    construction_error: &PyErr,
) -> PyErr {
    let label = code.map_or_else(String::new, |code| format!(" [{code}]"));
    let error = PyException::new_err(format!(
        "{message}{label} (typed exception construction failed: {construction_error})"
    ));
    let value = error.value(py);
    match value
        .setattr("message", message)
        .and_then(|()| value.setattr("code", code))
    {
        Ok(()) => error,
        Err(attribute_error) => attribute_error,
    }
}

/// `OSError` for an operating-system code. On Windows the code is a Win32 error, which Python
/// maps to its own errno from `winerror`; elsewhere it is the errno itself.
#[cfg(windows)]
fn os_error(code: i32, message: String) -> PyErr {
    pyo3::exceptions::PyOSError::new_err((None::<i32>, message, None::<String>, code))
}

#[cfg(not(windows))]
fn os_error(code: i32, message: String) -> PyErr {
    pyo3::exceptions::PyOSError::new_err((code, message))
}

fn attach_error_source(
    py_error: PyErr,
    source: Option<&(dyn std::error::Error + 'static)>,
) -> PyErr {
    let Some(source) = source else {
        return py_error;
    };

    let mut links = Vec::new();
    let mut current = Some(source);
    while let Some(error) = current {
        links.push((error.to_string(), error.downcast_ref::<std::io::Error>()));
        current = error.source();
    }
    Python::attach(|py| {
        let mut cause = None;
        for (message, io) in links.into_iter().rev() {
            // An I/O failure keeps its Python identity: `OSError` with its errno.
            let next = match io.and_then(std::io::Error::raw_os_error) {
                Some(code) => os_error(code, message),
                None => PyException::new_err(message),
            };
            next.set_cause(py, cause);
            cause = Some(next);
        }
        py_error.set_cause(py, cause);
    });
    py_error
}

#[cfg(test)]
mod tests {
    use sc_composer::codes;
    use std::collections::BTreeMap;

    use crate::fs_fixture::temp_root;
    use sc_composer::{ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot};

    use super::*;

    #[test]
    fn committed_python_overlay_matches_the_class_table() {
        use crate::catalog_json::{CLASS_OVERRIDDEN, assert_snapshot, errors_path, overlay_value};
        let codes = codes::ALL
            .iter()
            .chain(sc_compose_config::codes::ALL)
            .chain(sc_error::standard::ALL);
        let omitted: Vec<_> = CLASS_OVERRIDDEN
            .iter()
            .copied()
            .filter(|wire| codes::ALL.iter().any(|code| code.wire() == *wire))
            .collect();
        let entries: Vec<_> = codes
            .filter(|code| !CLASS_OVERRIDDEN.contains(&code.wire()))
            .map(|code| {
                let name = exception_table::CLASS_EXCEPTION
                    .iter()
                    .find_map(|(class, name)| (*class == code.class()).then_some(*name))
                    .unwrap_or(exception_table::BASE);
                (code.wire(), serde_json::json!(name))
            })
            .collect();
        assert_snapshot(
            &errors_path(
                env!("CARGO_MANIFEST_DIR"),
                "sc-compose-py.python.overlay.json",
            ),
            &overlay_value("sc-compose-py", "python_exception", &entries, &omitted),
        );
    }

    /// Every code raises the v1.9.0 exception class (warnings raise none).
    #[test]
    fn every_code_keeps_its_v190_python_exception() {
        use sc_composer::codes::{
            CONFIG as Config, EXTRACT as Extract, INCLUDE as Include, NOTICE as Notice,
            RENDER as Render, RESOLVE as Resolve, VALIDATION as Validation,
        };
        const V190: &[(&str, sc_error::Class, i32, Option<&str>)] =
            include!("../../../crates/sc-composer/tests/data/error_class_v190.in");
        Python::initialize();
        Python::attach(|py| {
            let types = ExceptionTypes::get(py).unwrap();
            let codes = codes::ALL.iter().chain(sc_compose_config::codes::ALL);
            assert_eq!(V190.len(), codes.clone().count());
            for code in codes {
                let (wire, _, _, python) = V190.iter().find(|row| row.0 == code.wire()).unwrap();
                assert_eq!(code.wire(), *wire);
                let raised = types
                    .for_class(code.class())
                    .unwrap()
                    .bind(py)
                    .name()
                    .unwrap();
                assert_eq!(
                    Some(raised.to_string()).filter(|name| name != "ScComposeError"),
                    python.map(str::to_owned),
                    "{wire}"
                );
            }
        });
    }

    #[test]
    fn uncovered_classes_have_an_exception() {
        let classes: Vec<_> = codes::CLASSES
            .iter()
            .chain(sc_compose_config::codes::CLASSES)
            .chain(sc_error::standard::CLASSES)
            .copied()
            .collect();
        assert!(sc_error::uncovered_classes(exception_table::CLASS_EXCEPTION, &classes).is_empty());
    }

    /// A class that cannot be loaded is simulated with a controlled
    /// construction error; the fallback keeps code and message.
    #[test]
    fn fallback_exception_keeps_code_and_message() {
        Python::initialize();
        Python::attach(|py| {
            let cause = pyo3::exceptions::PyImportError::new_err("helper import failed");
            let error = fallback_exception(py, "bad input", Some("ERR_VAL_EMPTY"), &cause);
            let value = error.value(py);
            assert_eq!(value.get_type().name().unwrap(), "Exception");
            assert_eq!(
                value
                    .getattr("message")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "bad input"
            );
            assert_eq!(
                value
                    .getattr("code")
                    .unwrap()
                    .extract::<Option<String>>()
                    .unwrap(),
                Some("ERR_VAL_EMPTY".to_owned())
            );
            let text = value.str().unwrap().to_string();
            assert!(text.starts_with("bad input [ERR_VAL_EMPTY]"), "{text}");
            assert!(text.contains("helper import failed"), "{text}");

            let error = fallback_exception(py, "no code", None, &cause);
            let value = error.value(py);
            assert!(value.getattr("code").unwrap().is_none());
        });
    }

    /// The table loads all six classes from `exceptions.py` at once; every
    /// specific class derives from `ScComposeError` and is registered under
    /// its own name.
    #[test]
    fn exception_table_registers_six_classes_from_the_python_file() {
        Python::initialize();
        Python::attach(|py| {
            let module = PyModule::new(py, "_native").unwrap();
            register(&module).unwrap();
            let types = ExceptionTypes::get(py).unwrap();
            let base = types.classes[0].bind(py);
            for (name, class) in types.named() {
                let class = class.bind(py);
                assert_eq!(class.name().unwrap(), name);
                assert_eq!(class.module().unwrap(), "builtins");
                assert!(class.is_subclass(base).unwrap(), "{name}");
                assert!(module.getattr(name).unwrap().is(class), "{name}");
            }
            assert!(EXCEPTION_HELPERS.lines().count() > 1);
        });
    }

    #[test]
    fn library_occurrence_hint_precedes_row_hint_exactly_once() {
        Python::initialize();
        Python::attach(|py| {
            let error = codes::err_render_template("controlled render failure")
                .with_hint("inspect the controlled template");
            let raised = compose_error_to_pyerr(error);
            let hints = raised
                .value(py)
                .getattr("recovery_hints")
                .unwrap()
                .extract::<Vec<String>>()
                .unwrap();
            assert_eq!(
                hints,
                [
                    "inspect the controlled template",
                    "Fix the template at the reported location.",
                ]
            );
        });
    }

    #[test]
    fn typed_path_hint_preserves_stored_occurrence_text_once() {
        Python::initialize();
        Python::attach(|py| {
            let missing = temp_root("python-typed-hint").join("missing.json");
            let error = sc_composer::load_var_file(&missing).unwrap_err();
            assert!(matches!(
                &sc_composer::recovery_hints(&error)[0].kind,
                sc_composer::RecoveryHintKind::InspectPath { path } if path == &missing
            ));
            let raised = compose_error_to_pyerr(error);
            let hints = raised
                .value(py)
                .getattr("recovery_hints")
                .unwrap()
                .extract::<Vec<String>>()
                .unwrap();
            assert_eq!(
                hints,
                [
                    format!("inspect {}", missing.display()),
                    sc_error::standard::ERR_IO.hint().to_owned(),
                ]
            );
        });
    }

    #[test]
    fn helper_errors_expose_message_and_code_attributes() {
        Python::initialize();
        Python::attach(|py| {
            let module = PyModule::new(py, "_native").unwrap();
            register(&module).unwrap();
            let err = compose_error_to_pyerr(codes::err_val_empty().with_message("bad input"));
            let exc = err.value(py);
            assert_eq!(exc.get_type().name().unwrap(), "ScValidationError");
            assert_eq!(
                exc.getattr("message").unwrap().extract::<String>().unwrap(),
                "bad input"
            );
            assert_eq!(
                exc.getattr("code")
                    .unwrap()
                    .extract::<Option<String>>()
                    .unwrap(),
                Some("ERR_VAL_EMPTY".to_owned())
            );

            let argument = compose_error_to_pyerr(
                sc_error::Error::argument("value", "a string", "int").with_message("bad argument"),
            );
            assert_eq!(
                argument.value(py).get_type().name().unwrap(),
                "ScComposeError"
            );
            assert_eq!(
                argument
                    .value(py)
                    .getattr("code")
                    .unwrap()
                    .extract::<Option<String>>()
                    .unwrap(),
                Some("ERR_ARGUMENT".to_owned())
            );

            let err = compose_error_to_pyerr(codes::err_config_parse("bad config"));
            let exc = err.value(py);
            assert_eq!(exc.get_type().name().unwrap(), "ScConfigError");
            assert_eq!(
                exc.getattr("code")
                    .unwrap()
                    .extract::<Option<String>>()
                    .unwrap(),
                Some("ERR_CONFIG_PARSE".to_owned())
            );
            let root_path = temp_root("python-error-fallback");
            let request = ComposeRequest {
                runtime: None,
                mode: ComposeMode::File {
                    template_path: root_path.join("missing.md.j2"),
                },
                root: ConfiningRoot::new(&root_path).unwrap(),
                vars_input: BTreeMap::new(),
                vars_env: BTreeMap::new(),
                vars_defaults: BTreeMap::new(),
                guidance_block: None,
                user_prompt: None,
                policy: ComposePolicy::default(),
            };
            let err = sc_composer::resolve_template_path(&request).unwrap_err();
            let pyerr = compose_error_to_pyerr(err);
            let exc = pyerr.value(py);
            assert_eq!(exc.get_type().name().unwrap(), "ScResolveError");
            assert_eq!(
                exc.getattr("code")
                    .unwrap()
                    .extract::<Option<String>>()
                    .unwrap(),
                Some("ERR_RESOLVE_NOT_FOUND".to_owned())
            );
        });
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::{PyScError, guard, outcome_fns};
    use crate::convert::Fail;
    use pyo3::exceptions::{
        PyAttributeError, PyKeyboardInterrupt, PyMemoryError, PySystemExit, PyTypeError,
    };
    use pyo3::prelude::*;
    use serde_json::Value;

    fn as_json(py: Python<'_>, value: &Bound<'_, PyAny>) -> Value {
        let text: String = py
            .import("json")
            .unwrap()
            .call_method1("dumps", (value,))
            .unwrap()
            .extract()
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn scerror_getters_match_the_canonical_conformance_document() {
        Python::initialize();
        Python::attach(|py| {
            let inner = sc_error::conformance::full_failure();
            let document = inner.to_json();
            let expected: Value = serde_json::from_str(&document).unwrap();
            let error = Py::new(py, PyScError::from(inner)).unwrap();
            let value = error.bind(py);
            for (property, key) in [
                ("code", "code"),
                ("class_name", "class"),
                ("severity", "severity"),
                ("message", "message"),
            ] {
                assert_eq!(
                    value
                        .getattr(property)
                        .unwrap()
                        .extract::<String>()
                        .unwrap(),
                    expected[key].as_str().unwrap()
                );
            }
            for property in ["details", "hints", "cause"] {
                assert_eq!(
                    as_json(py, &value.getattr(property).unwrap()),
                    expected[property]
                );
            }
            let actual: String = value.call_method0("to_json").unwrap().extract().unwrap();
            assert_eq!(actual, document);
            sc_error::conformance::assert_complete(&actual).unwrap();
            assert_eq!(
                value.str().unwrap().extract::<String>().unwrap(),
                "custom-message-marker"
            );
            assert_eq!(
                value.repr().unwrap().extract::<String>().unwrap(),
                "ScError(code='ERR_CONFORMANCE', message='custom-message-marker')"
            );
            assert!(
                value
                    .setattr("message", "changed")
                    .unwrap_err()
                    .is_instance_of::<PyAttributeError>(py)
            );
        });
    }

    #[test]
    fn details_and_cause_reuse_the_cache_without_exposing_mutable_state() {
        Python::initialize();
        Python::attach(|py| {
            let error = PyScError::from(sc_error::conformance::full_failure());
            assert!(error.parsed.get().is_none());
            let first = error.details(py).unwrap();
            let cached = std::ptr::from_ref(error.parsed.get().unwrap());
            let expected = error.document()["details"].clone();
            first.bind(py).set_item("text", "changed").unwrap();
            let _ = error.cause(py).unwrap();
            assert_eq!(cached, std::ptr::from_ref(error.parsed.get().unwrap()));
            assert_eq!(as_json(py, error.details(py).unwrap().bind(py)), expected);
        });
    }

    #[test]
    fn guard_returns_success_and_canonical_errors_and_maps_panics() {
        Python::initialize();
        Python::attach(|py| {
            assert_eq!(
                guard(|| Ok(7_i32))
                    .unwrap()
                    .bind(py)
                    .extract::<i32>()
                    .unwrap(),
                7
            );
            let failed = guard::<()>(|| Err(sc_error::conformance::full_failure().into())).unwrap();
            let failed = failed.bind(py).extract::<PyRef<'_, PyScError>>().unwrap();
            sc_error::conformance::assert_complete(&failed.to_json()).unwrap();
            let panicked = guard::<()>(|| panic!("controlled boundary panic")).unwrap();
            let panicked = panicked.bind(py).extract::<PyRef<'_, PyScError>>().unwrap();
            assert_eq!(panicked.code(), "ERR_INTERNAL");
            assert!(panicked.message().contains("controlled boundary panic"));
        });
    }

    #[test]
    fn guard_preserves_the_identity_of_raised_python_exceptions() {
        Python::initialize();
        Python::attach(|py| {
            for raised in [
                PyKeyboardInterrupt::new_err("sentinel"),
                PySystemExit::new_err("sentinel"),
                PyMemoryError::new_err("sentinel"),
                PyTypeError::new_err("sentinel"),
            ] {
                let original = raised.value(py).clone().unbind();
                let actual = guard::<()>(|| Err(Fail::Raise(raised))).unwrap_err();
                assert!(actual.value(py).is(original.bind(py)));
            }
        });
    }

    outcome_fns! {
        #[pyfunction]
        #[pyo3(signature = (value=7))]
        fn macro_probe(value: i32) -> i32 { Ok(value) }
    }

    #[test]
    fn outcome_macro_preserves_pyo3_defaults_and_keyword_calls() {
        Python::initialize();
        Python::attach(|py| {
            let module = PyModule::new(py, "outcome_probe").unwrap();
            module
                .add_function(wrap_pyfunction!(macro_probe, &module).unwrap())
                .unwrap();
            let function = module.getattr("macro_probe").unwrap();
            assert_eq!(function.call0().unwrap().extract::<i32>().unwrap(), 7);
            let kwargs = pyo3::types::PyDict::new(py);
            kwargs.set_item("value", 11).unwrap();
            assert_eq!(
                function
                    .call((), Some(&kwargs))
                    .unwrap()
                    .extract::<i32>()
                    .unwrap(),
                11
            );
        });
    }
}
