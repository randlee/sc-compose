use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors::validation_error;

pub(super) fn expect_dict<'py>(
    value: &'py Bound<'py, PyAny>,
    message: &str,
) -> PyResult<&'py Bound<'py, PyDict>> {
    value
        .cast::<PyDict>()
        .map_err(|_error| validation_error(message))
}

pub(super) fn extract_string_key(value: &Bound<'_, PyAny>, message: &str) -> PyResult<String> {
    value
        .extract::<String>()
        .map_err(|_error| validation_error(message))
}

/// Convert an optional iterable without restricting its Python iterable protocol.
pub(crate) fn collect_optional<T>(
    value: Option<&Bound<'_, PyAny>>,
    mut convert: impl FnMut(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Vec<T>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    // A string iterates into characters: a list-of-things argument given one is a shape error.
    if value.is_instance_of::<pyo3::types::PyString>() {
        return Err(validation_error("expected a list, not a string"));
    }
    value.try_iter()?.map(|item| convert(&item?)).collect()
}
