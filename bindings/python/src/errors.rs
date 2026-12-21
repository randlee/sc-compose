use std::ffi::CString;

use crate::exception_table::{self, EXCEPTION_NAMES};
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyType;
use sc_composer::{ComposeError, ExtractionDiagnostic, OutputCheckError, WriteError, codes, hints};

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

/// Adapt composition failures while retaining configured-root escape diagnostics.
pub(crate) fn roots_err(roots: &[String]) -> impl Fn(ComposeError) -> PyErr + '_ {
    move |error| match error.code() {
        Some(code) if code == codes::ERR_RESOLVE_ESCAPE || code == codes::ERR_INCLUDE_ESCAPE => {
            let message = format!("{}\n{}", error.message(), roots.join("\n"));
            exception_with_details(
                error.class(),
                &message,
                error.code().map(sc_error::Code::wire),
                ExceptionDetails::with_hints(&hints(&error)),
            )
        }
        _ => compose_error_to_pyerr(error),
    }
}

/// Raise any composition failure as the Python class of its family.
pub(crate) fn compose_error_to_pyerr(error: impl Into<ComposeError>) -> PyErr {
    let error = error.into();
    let py_error = exception_with_details(
        error.class(),
        error.message(),
        error.code().map(sc_error::Code::wire),
        ExceptionDetails::with_hints(&hints(&error)),
    );
    attach_error_source(py_error, std::error::Error::source(&error))
}

pub(crate) fn checked_compose_error_to_pyerr(error: ComposeError) -> PyErr {
    if let Some(check) = error.detail::<OutputCheckError>() {
        output_check_error_to_pyerr(check)
    } else {
        compose_error_to_pyerr(error)
    }
}

/// Raise a checked-render rejection with the CLI's diagnostic code
/// (`ERR_RENDER_JSON_MALFORMED`, ...) and its redacted location message.
pub(crate) fn output_check_error_to_pyerr(error: &OutputCheckError) -> PyErr {
    let diagnostic = error.diagnostics.first();
    let message = diagnostic.map_or_else(
        || error.to_string(),
        |diagnostic| format!("{error}: {}", diagnostic.message),
    );
    let code = diagnostic.map(|diagnostic| diagnostic.code);
    let recovery_hints = diagnostic
        .and_then(|diagnostic| diagnostic.hints.clone())
        .unwrap_or_default();
    exception_with_details(
        code.map_or(codes::RENDER, sc_error::Code::class),
        &message,
        code.map(sc_error::Code::wire),
        ExceptionDetails {
            recovery_hints,
            ..ExceptionDetails::default()
        },
    )
}

pub(crate) fn write_error_to_pyerr(error: &WriteError) -> PyErr {
    let diagnostic = error.diagnostic();
    let details = ExceptionDetails::with_hints(&error.hints());
    let source = std::error::Error::source(error);
    let message = source.map_or_else(
        || diagnostic.message.clone(),
        |source| format!("{}: {source}", diagnostic.message),
    );
    let py_error = exception_with_details(
        diagnostic.code.class(),
        &message,
        Some(diagnostic.code.wire()),
        details,
    );
    attach_error_source(py_error, source)
}

pub(crate) fn validation_error(message: impl Into<String>) -> PyErr {
    exception_with_attrs(codes::VALIDATION, &message.into(), None)
}

pub(crate) fn parse_error(error: impl std::fmt::Display) -> PyErr {
    compose_error_to_pyerr(codes::err_config_parse(error))
}

pub(crate) fn coded_error_with_hints(
    message: impl Into<String>,
    code: Option<sc_error::Code>,
    recovery_hints: Vec<String>,
) -> PyErr {
    exception_with_details(
        code.map_or(codes::CONFIG, sc_error::Code::class),
        &message.into(),
        code.map(sc_error::Code::wire),
        ExceptionDetails {
            recovery_hints,
            ..ExceptionDetails::default()
        },
    )
}

/// Map the pure extraction contract onto the adapter's existing configuration
/// error family. Extraction is an in-memory input operation, and its stable
/// Rust diagnostic code remains available through the Python exception.
pub(crate) fn extract_error_to_pyerr(error: &ComposeError) -> PyErr {
    let diagnostic = error.detail::<ExtractionDiagnostic>();
    let details = ExceptionDetails {
        diagnostic_kind: diagnostic.map(|diagnostic| crate::wire::enum_string(diagnostic.kind)),
        diagnostic_message: diagnostic.map(|diagnostic| diagnostic.message.clone()),
        diagnostic_occurrence: diagnostic
            .and_then(|diagnostic| diagnostic.occurrence.map(|index| index.0)),
        ..ExceptionDetails::with_hints(&hints(error))
    };
    exception_with_details(
        error.class(),
        error.message(),
        error.code().map(sc_error::Code::wire),
        details,
    )
}

fn exception_with_attrs(class: sc_error::Class, message: &str, code: Option<&str>) -> PyErr {
    exception_with_details(class, message, code, ExceptionDetails::default())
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

fn attach_error_source(
    py_error: PyErr,
    source: Option<&(dyn std::error::Error + 'static)>,
) -> PyErr {
    let Some(source) = source else {
        return py_error;
    };

    let mut messages = Vec::new();
    let mut current = Some(source);
    while let Some(error) = current {
        messages.push(error.to_string());
        current = error.source();
    }
    Python::attach(|py| {
        let mut cause = None;
        for message in messages.into_iter().rev() {
            let next = PyException::new_err(message);
            next.set_cause(py, cause);
            cause = Some(next);
        }
        py_error.set_cause(py, cause);
    });
    py_error
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::fs_fixture::temp_root;
    use sc_composer::{ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot};

    use super::*;

    #[test]
    fn committed_python_overlay_matches_the_class_table() {
        use crate::catalog_json::{CLASS_OVERRIDDEN, assert_snapshot, errors_path, overlay_value};
        let codes = codes::ALL.iter().chain(sc_compose_config::codes::ALL);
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

            let uncoded = validation_error("uncoded input");
            assert_eq!(
                uncoded.value(py).get_type().name().unwrap(),
                "ScValidationError"
            );
            assert!(uncoded.value(py).getattr("code").unwrap().is_none());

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
