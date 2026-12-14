use pyo3::prelude::*;
use sc_composer::ConfiningRoot;

use crate::convert::helpers::{coerce_path_like, collect_optional};
use crate::errors::config_error;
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
    let path = coerce_path_like(value)?;
    ConfiningRoot::new(path)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))
}
