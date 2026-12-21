//! The Python argument boundary: one typed error path and unchanged exceptional raises.
use std::sync::OnceLock;

use pyo3::PyTypeInfo;
use pyo3::exceptions::{PyKeyboardInterrupt, PyMemoryError, PyOverflowError, PySystemExit};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyType};

#[derive(Debug)]
pub(crate) enum Fail {
    Error(sc_error::Error),
    Raise(PyErr),
}
impl From<sc_error::Error> for Fail {
    fn from(error: sc_error::Error) -> Self {
        Self::Error(error)
    }
}
impl From<PyErr> for Fail {
    fn from(error: PyErr) -> Self {
        Self::Raise(error)
    }
}
impl From<Fail> for PyErr {
    fn from(error: Fail) -> Self {
        match error {
            Fail::Error(error) => crate::errors::compose_error_to_pyerr(error),
            Fail::Raise(error) => error,
        }
    }
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct Param {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) expected: String,
    #[cfg(test)]
    pub(crate) wrong: Vec<String>,
}
pub(crate) fn params() -> &'static [Param] {
    static ROWS: OnceLock<Vec<Param>> = OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_str(include_str!("params.json")).expect("checked argument table")
    })
}

pub(super) fn param(id: &str) -> &'static Param {
    params()
        .iter()
        .find(|row| row.id == id)
        .expect("argument id must name a checked row")
}

#[derive(Debug)]
struct PyCause(String);
impl std::fmt::Display for PyCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for PyCause {}

pub(crate) fn special(py: Python<'_>, error: &PyErr) -> bool {
    error.is_instance_of::<PyKeyboardInterrupt>(py)
        || error.is_instance_of::<PySystemExit>(py)
        || error.is_instance_of::<PyMemoryError>(py)
}

pub(crate) fn arg<'a, 'py, T: FromPyObject<'a, 'py>>(
    id: &'static str,
    value: &'a Bound<'py, PyAny>,
) -> Result<T, Fail> {
    value.extract::<T>().map_err(|cause| {
        let cause: PyErr = cause.into();
        arg_error(id, value, cause)
    })
}

pub(crate) fn arg_error(
    id: &'static str,
    value: &Bound<'_, PyAny>,
    cause: impl Into<Option<PyErr>>,
) -> Fail {
    let cause = cause.into();
    if cause
        .as_ref()
        .is_some_and(|cause| special(value.py(), cause))
        && let Some(cause) = cause
    {
        return Fail::Raise(cause);
    }
    let row = param(id);
    let type_name = match native_type_name(&value.get_type(), "__name__") {
        Ok(name) => name,
        Err(raised) => return Fail::Raise(raised),
    };
    let (given, cause) = if value.is_instance_of::<PyInt>()
        && cause
            .as_ref()
            .is_some_and(|cause| cause.is_instance_of::<PyOverflowError>(value.py()))
    {
        match value.repr().and_then(|repr| repr.extract::<String>()) {
            Ok(repr) => {
                let mut chars = repr.chars();
                let mut bounded: String = chars.by_ref().take(40).collect();
                if chars.next().is_some() {
                    bounded.push_str("...");
                }
                (bounded, cause)
            }
            Err(raised) if special(value.py(), &raised) => return Fail::Raise(raised),
            Err(raised) => (type_name, Some(raised)),
        }
    } else {
        (type_name, cause)
    };
    let error = sc_error::Error::argument(&row.name, &row.expected, given);
    Fail::Error(match cause {
        Some(cause) => match cause_text(value.py(), &cause) {
            Ok(text) => error.with_source(PyCause(text)),
            Err(raised) => return Fail::Raise(raised),
        },
        None => error,
    })
}

/// Read builtin type descriptors directly, bypassing caller metaclass attribute hooks.
fn native_type_name(ty: &Bound<'_, PyType>, field: &str) -> PyResult<String> {
    PyType::type_object(ty.py())
        .getattr("__dict__")?
        .get_item(field)?
        .call_method1("__get__", (ty,))?
        .extract()
}

/// Read the original exception's text once; never stringify a secondary exception.
fn cause_text(py: Python<'_>, cause: &PyErr) -> PyResult<String> {
    let name = native_type_name(&cause.get_type(py), "__qualname__")?;
    match cause.value(py).str() {
        Ok(message) => Ok(format!("{name}: {}", message.to_string_lossy())),
        Err(raised) if special(py, &raised) => Err(raised),
        Err(raised) => Ok(format!(
            "{name}: __str__ raised {}",
            native_type_name(&raised.get_type(py), "__qualname__")?
        )),
    }
}

pub(crate) fn arg_or<'a, 'py, T: FromPyObject<'a, 'py>>(
    id: &'static str,
    value: Option<&'a Bound<'py, PyAny>>,
    default: T,
) -> Result<T, Fail> {
    value.map_or(Ok(default), |value| arg(id, value))
}

pub(crate) fn arg_opt<'a, 'py, T: FromPyObject<'a, 'py>>(
    id: &'static str,
    value: Option<&'a Bound<'py, PyAny>>,
) -> Result<Option<T>, Fail> {
    value.map(|value| arg(id, value)).transpose()
}
