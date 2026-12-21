use pyo3::prelude::*;
use sc_composer::ConfiningRoot;
use std::path::PathBuf;

use crate::convert::{arg, helpers::collect_optional};
use crate::errors::compose_error_to_pyerr;
use crate::types::PyConfiningRoot;

pub(crate) fn extract_allowed_roots(
    id: &'static str,
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<ConfiningRoot>> {
    collect_optional(id, value, extract_allowed_root)
}

fn extract_allowed_root(value: &Bound<'_, PyAny>) -> PyResult<ConfiningRoot> {
    if let Ok(root) = value.extract::<PyRef<'_, PyConfiningRoot>>() {
        return Ok(root.inner.clone());
    }
    let path: PathBuf = arg("convert.allowed_roots.item", value)?;
    ConfiningRoot::new(path).map_err(compose_error_to_pyerr)
}
