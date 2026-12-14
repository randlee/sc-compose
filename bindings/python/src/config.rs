//! Configuration adapter for Python read operations.

use pyo3::prelude::*;
use sc_composer::{ComposePolicy, ConfiningRoot};

pub(crate) fn apply_config(
    py: Python<'_>,
    root: &ConfiningRoot,
    policy: &mut ComposePolicy,
) -> PyResult<Vec<String>> {
    let settings = sc_compose_config::load(&sc_compose_config::LoadContext::from_process(
        root.as_path().to_path_buf(),
    ));
    let warnings = py.import("warnings")?;
    for warning in &settings.warnings {
        warnings.call_method1("warn", (format!("{}: {warning:?}", warning.code()),))?;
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
