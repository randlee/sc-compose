use std::path::PathBuf;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::errors::validation_error;

pub(crate) fn coerce_path_like(value: &Bound<'_, PyAny>) -> PyResult<PathBuf> {
    value.extract::<PathBuf>()
}

pub(super) fn expect_dict<'py>(
    value: &'py Bound<'py, PyAny>,
    message: &str,
) -> PyResult<&'py Bound<'py, PyDict>> {
    value
        .cast::<PyDict>()
        .map_err(|_error| validation_error(message.to_owned(), None))
}

pub(super) fn extract_string_key(value: &Bound<'_, PyAny>, message: &str) -> PyResult<String> {
    value
        .extract::<String>()
        .map_err(|_error| validation_error(message.to_owned(), None))
}

/// Convert an optional iterable without restricting its Python iterable protocol.
pub(super) fn collect_optional<T>(
    value: Option<&Bound<'_, PyAny>>,
    mut convert: impl FnMut(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Vec<T>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    value.try_iter()?.map(|item| convert(&item?)).collect()
}
