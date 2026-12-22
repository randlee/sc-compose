use pyo3::prelude::*;
use pyo3::types::PyString;

use super::{Fail, arg_error};

/// Convert a caller iterable once; stop at the first conversion or protocol error.
pub(crate) fn collect_optional<'py, T, E: From<Fail>>(
    id: &'static str,
    value: Option<&Bound<'py, PyAny>>,
    mut convert: impl FnMut(&Bound<'py, PyAny>) -> Result<T, E>,
) -> Result<Vec<T>, E> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_instance_of::<PyString>() {
        return Err(arg_error(id, value, None).into());
    }
    let iterator = value
        .try_iter()
        .map_err(|cause| E::from(arg_error(id, value, cause)))?;
    iterator
        .map(|item| {
            let item = item.map_err(|cause| E::from(arg_error(id, value, cause)))?;
            convert(&item)
        })
        .collect()
}
