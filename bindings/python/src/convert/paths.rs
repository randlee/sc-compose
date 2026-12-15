use pyo3::prelude::*;
use sc_composer::ConfiningRoot;
use std::path::PathBuf;

use crate::convert::helpers::collect_optional;
use crate::errors::parse_error;
use crate::types::PyConfiningRoot;

pub(crate) fn extract_allowed_roots(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<ConfiningRoot>> {
    collect_optional(value, extract_allowed_root)
}

fn extract_allowed_root(value: &Bound<'_, PyAny>) -> PyResult<ConfiningRoot> {
    if let Ok(root) = value.extract::<PyRef<'_, PyConfiningRoot>>() {
        return Ok(root.inner.clone());
    }
    let path = value.extract::<PathBuf>()?;
    ConfiningRoot::new(path).map_err(parse_error)
}
