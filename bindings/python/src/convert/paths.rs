use pyo3::prelude::*;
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
    let mut settings = load(root.as_path(), &Environment::from_process());
    let mut policy = policy.map_or_else(ComposePolicy::default, |policy| policy.inner.clone());
    let mut accepted = Vec::new();
    for entry in settings.roots.roots.drain(..) {
        match ConfiningRoot::new(&entry.path) {
            Ok(root) => {
                policy.allowed_roots.push(root);
                accepted.push(entry);
            }
            Err(error) => {
                settings.warnings.push(format!(
                    "{} allowed_roots.{}: {error}",
                    entry.source, entry.name
                ));
                settings.roots.skipped.push(sc_compose_config::Skipped {
                    name: entry.name,
                    source: entry.source,
                    reason: error.to_string(),
                });
            }
        }
    }
    settings.roots.roots = accepted;
    let warnings = py.import("warnings")?;
    for message in &settings.warnings {
        warnings.call_method1(
            "warn",
            (message, py.get_type::<pyo3::exceptions::PyUserWarning>()),
        )?;
    }
    Ok((policy, settings.roots.describe()))
}
