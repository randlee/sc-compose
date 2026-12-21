//! Configuration adapter for Python read operations.

use pyo3::prelude::*;
use sc_composer::{ComposePolicy, ConfiningRoot};

use crate::errors::parse_error;

pub(crate) fn apply_config(
    py: Python<'_>,
    root: &ConfiningRoot,
    policy: &mut ComposePolicy,
) -> PyResult<Vec<String>> {
    let settings = sc_compose_config::load_from(root.as_path()).map_err(parse_error)?;
    warn_all(py, &settings.warnings)?;
    let report = settings.root_report_for(root.as_path());
    policy.allowed_roots.extend(
        settings
            .allowed_roots
            .into_iter()
            .map(|root| ConfiningRoot::from_path_buf(root.path)),
    );
    Ok(report)
}

pub(crate) fn warn_all(
    py: Python<'_>,
    warnings: &[sc_compose_config::ConfigWarning],
) -> PyResult<()> {
    let module = py.import("warnings")?;
    for warning in warnings {
        module.call_method1("warn", (warning.coded_message(),))?;
    }
    Ok(())
}
