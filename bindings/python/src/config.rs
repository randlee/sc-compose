//! Configuration adapter for Python read operations.

use pyo3::prelude::*;
use sc_composer::{ComposePolicy, ConfiningRoot};

use crate::errors::config_error;

pub(crate) fn apply_config(
    py: Python<'_>,
    root: &ConfiningRoot,
    policy: &mut ComposePolicy,
) -> PyResult<Vec<String>> {
    let settings = sc_compose_config::load_from(root.as_path())
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    let warnings = py.import("warnings")?;
    for warning in &settings.warnings {
        warnings.call_method1("warn", (format!("{}: {warning}", warning.code()),))?;
    }
    let report = settings.root_report();
    policy.allowed_roots.extend(
        settings
            .allowed_roots
            .into_iter()
            .map(|root| ConfiningRoot::from_path_buf(root.path)),
    );
    Ok(report)
}
