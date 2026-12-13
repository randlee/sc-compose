use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};
use sc_compose_config::{Environment, load};
use sc_composer::{ComposePolicy, ConfiningRoot};

use crate::convert::helpers::coerce_path_like;
use crate::errors::config_error;
use crate::types::{PyComposePolicy, PyConfiningRoot};

pub(crate) fn extract_allowed_roots(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<ConfiningRoot>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_instance_of::<PyString>() || value.is_instance_of::<PyBytes>() {
        return Err(config_error(
            "allowed_roots must be an iterable of paths, not a string or bytes".to_owned(),
            Some("ERR_CONFIG_PARSE"),
        ));
    }
    let mut roots = Vec::new();
    for item in value.try_iter()? {
        roots.push(extract_allowed_root(&item?)?);
    }
    Ok(roots)
}

fn extract_allowed_root(value: &Bound<'_, PyAny>) -> PyResult<ConfiningRoot> {
    if let Ok(root) = value.extract::<PyRef<'_, PyConfiningRoot>>() {
        return Ok(root.inner.clone());
    }
    confining_root(value)
}

pub(crate) fn confining_root(value: &Bound<'_, PyAny>) -> PyResult<ConfiningRoot> {
    ConfiningRoot::new(coerce_path_like(value)?)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))
}

/// Load configuration once and merge it with a caller-owned policy snapshot.
pub(crate) fn effective_policy(
    py: Python<'_>,
    root: &ConfiningRoot,
    policy: Option<&PyComposePolicy>,
) -> PyResult<(ComposePolicy, String)> {
    let environment = Environment::from_process().map_err(|error| {
        config_error(
            format!("failed to determine current directory: {error}"),
            Some("ERR_CONFIG_PARSE"),
        )
    })?;
    let settings = load(root.as_path(), &environment);
    let mut policy = policy.map_or_else(ComposePolicy::default, |policy| policy.inner.clone());
    policy.allowed_roots.extend(
        settings
            .roots
            .paths()
            .into_iter()
            .map(ConfiningRoot::from_path_buf),
    );
    let warnings = py.import("warnings")?;
    for message in &settings.warnings {
        warnings.call_method1(
            "warn",
            (message, py.get_type::<pyo3::exceptions::PyUserWarning>()),
        )?;
    }
    Ok((policy, settings.roots.describe()))
}
