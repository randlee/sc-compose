use pyo3::prelude::*;

pub(crate) fn serde_failure(
    what: &str,
) -> impl FnOnce(serde_json::Error) -> crate::convert::Fail + '_ {
    move |source| sc_error::Error::internal(what).with_source(source).into()
}

/// The canonical Rust error as a frozen Python value: the only sc-compose error.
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
    ($($(#[$attribute:meta])* $visibility:vis fn $name:ident($($args:tt)*) -> $value:ty { $($body:tt)* })*) => {
        $(
            $(#[$attribute])*
            $visibility fn $name($($args)*) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
                $crate::errors::guard(|| -> Result<$value, $crate::convert::Fail> { $($body)* })
            }
        )*
    };
}
pub(crate) use outcome_fns;

#[cfg(test)]
mod outcome_tests {
    use super::{PyScError, guard};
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
            assert_eq!(actual, sc_error::conformance::full_failure().to_json());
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
            assert_eq!(
                failed.to_json(),
                sc_error::conformance::full_failure().to_json()
            );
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
