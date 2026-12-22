use std::path::PathBuf;

use pyo3::prelude::*;
use sc_composer_beads::{BeadId, BeadOperation, BeadRenderBy, DirectPourInput, run_direct_pour};

use super::{
    Fail, PyBeadComposeReceipt, Reply, coerce_path, load_execution_config, parse_bead_variables,
    reply, warn_diagnostics,
};

/// Execute a formula using the direct-pour Beads interface.
#[pyfunction(signature = (formula, *, variables=None, root=None, dry_run=super::Arg(Ok(false)), render_by=super::Arg(Ok(None)), strict=super::Arg(Ok(false)), allow_uncommitted=super::Arg(Ok(false))), text_signature = "(formula, *, variables=None, root=None, dry_run=False, render_by=None, strict=False, allow_uncommitted=False)")]
pub(super) fn pour_formula(
    formula: &Bound<'_, PyAny>,
    variables: Option<&Bound<'_, PyAny>>,
    root: Option<&Bound<'_, PyAny>>,
    dry_run: super::Arg<bool>,
    render_by: super::Arg<Option<String>>,
    strict: super::Arg<bool>,
    allow_uncommitted: super::Arg<bool>,
) -> Reply<PyBeadComposeReceipt> {
    reply(|| {
        let py = formula.py();
        let dry_run = dry_run.get(py, "dry_run", super::A_BOOL)?;
        let render_by = render_by.get(py, "render_by", super::A_STR)?;
        let strict = strict.get(py, "strict", super::A_BOOL)?;
        let allow_uncommitted = allow_uncommitted.get(py, "allow_uncommitted", super::A_BOOL)?;
        let formula = coerce_path(py, formula, "formula")?;
        let operand = formula.to_string_lossy().into_owned();
        let variables = parse_bead_variables(py, "variables", variables)?;
        let parent = root
            .map(|value| {
                let path = coerce_path(py, value, "root")?;
                BeadId::new(path.to_string_lossy().into_owned()).map_err(Fail::Error)
            })
            .transpose()?;
        let working_directory = PathBuf::from(".");
        let (allowed_roots, bd_executable) = load_execution_config(py, &working_directory)?;
        let render_by = BeadRenderBy::try_from(render_by.as_deref().unwrap_or("sc-compose"))
            .map_err(super::request_error)?;
        let input = DirectPourInput {
            operand,
            working_directory,
            variables: variables.into_iter().collect(),
            operation: BeadOperation::pour(dry_run),
            parent,
            render_by,
            strict,
            allow_uncommitted,
            bd_executable,
            allowed_roots,
        };
        project_direct(py, py.detach(|| run_direct_pour(input)))
    })
}

fn project_direct(
    py: Python<'_>,
    result: Result<sc_composer_beads::DirectPourOutcome, sc_composer_beads::BeadComposeError>,
) -> Result<PyBeadComposeReceipt, Fail> {
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(error) => {
            if let Some(warning) = sc_composer_beads::cleanup_warning(&error) {
                warn_diagnostics(py, &[warning])?;
            }
            return Err(Fail::Error(error));
        }
    };
    super::project_receipt(
        py,
        outcome.receipt,
        outcome.refusal.as_ref(),
        &outcome.ephemeral_paths,
        &outcome.diagnostics,
    )
}

#[cfg(test)]
#[path = "../../../crates/test-support/bounded_command.rs"]
mod bounded_command;

#[cfg(test)]
mod tests {
    use super::*;
    use sc_composer_beads::{BeadComposeError, BeadDiagnostic, DirectPourOutcome};

    fn success_outcome() -> DirectPourOutcome {
        DirectPourOutcome {
            receipt: serde_json::from_value(serde_json::json!({
                "schema": "sc-compose/beads/v1", "operation": "pour",
                "rendered_formula": "plan.formula.toml", "stages": [], "outcome": "succeeded"
            }))
            .unwrap(),
            diagnostics: vec![BeadDiagnostic {
                code: "WARN_BEADS_STAGING_CLEANUP".into(),
                message: "controlled cleanup failure".into(),
                details: None,
                recovery: None,
                error: None,
            }],
            refusal: None,
            ephemeral_paths: vec![],
        }
    }

    fn cleanup_failed_error() -> BeadComposeError {
        sc_composer_beads::error::cleanup_failed(
            sc_composer_beads::codes::beads_bd_unavailable("missing-bd"),
            "staging".into(),
            std::io::Error::other("controlled cleanup failure"),
        )
    }

    fn warning_recorder(
        py: Python<'_>,
    ) -> (
        pyo3::Bound<'_, pyo3::types::PyAny>,
        pyo3::Bound<'_, pyo3::types::PyAny>,
    ) {
        let warnings = py.import("warnings").unwrap();
        let kwargs = pyo3::types::PyDict::new(py);
        kwargs.set_item("record", true).unwrap();
        let caught = warnings
            .call_method("catch_warnings", (), Some(&kwargs))
            .unwrap();
        let records = caught.call_method1("__enter__", ()).unwrap();
        warnings.call_method1("simplefilter", ("always",)).unwrap();
        (caught, records)
    }

    fn assert_one_cleanup_warning(records: &pyo3::Bound<'_, pyo3::types::PyAny>, expected: &str) {
        let emitted = records.cast::<pyo3::types::PyList>().unwrap();
        assert_eq!(emitted.len(), 1);
        let message: String = emitted
            .get_item(0)
            .unwrap()
            .getattr("message")
            .unwrap()
            .str()
            .unwrap()
            .extract()
            .unwrap();
        assert_eq!(message, expected);
    }

    #[test]
    fn warnings_as_errors_preserve_direct_outcomes() {
        const CHILD: &str = "SC_COMPOSE_TEST_WARNING_OUTCOMES_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let outputs: Vec<_> = ["success", "error"]
                .into_iter()
                .map(|mode| {
                    bounded_command::run_command(
                        std::process::Command::new(std::env::current_exe().unwrap())
                            .args([
                                "--exact",
                                "direct::tests::warnings_as_errors_preserve_direct_outcomes",
                                "--nocapture",
                            ])
                            .env(CHILD, mode)
                            .env("PYTHONWARNINGS", "error"),
                    )
                })
                .collect();
            assert!(
                outputs.iter().all(|output| output.status.success()),
                "success child: {}\nerror child: {}",
                String::from_utf8_lossy(&outputs[0].stderr),
                String::from_utf8_lossy(&outputs[1].stderr)
            );
            return;
        }
        Python::initialize();
        Python::attach(|py| {
            py.import("warnings")
                .unwrap()
                .call_method1("warn", ("warning probe",))
                .unwrap_err();
            if std::env::var(CHILD).unwrap() == "success" {
                let projected = project_direct(py, Ok(success_outcome()))
                    .expect("receipt must survive warning escalation");
                assert_eq!(projected.outcome.kind, "succeeded");
                let (caught, records) = warning_recorder(py);
                let projected = project_direct(py, Ok(success_outcome()))
                    .expect("receipt must survive recorded warning");
                assert_eq!(projected.outcome.kind, "succeeded");
                assert_one_cleanup_warning(
                    &records,
                    "WARN_BEADS_STAGING_CLEANUP: controlled cleanup failure",
                );
                caught
                    .call_method1("__exit__", (py.None(), py.None(), py.None()))
                    .unwrap();
            } else {
                let projected = project_direct(py, Err(cleanup_failed_error()))
                    .expect_err("original error must survive warning escalation");
                let Fail::Error(error) = projected else {
                    panic!("expected native error value")
                };
                let code = error.code().wire();
                assert_eq!(code, "BEADS_BD_UNAVAILABLE");
                let (caught, records) = warning_recorder(py);
                let projected = project_direct(py, Err(cleanup_failed_error()))
                    .expect_err("original error must survive recorded warning");
                let Fail::Error(error) = projected else {
                    panic!("expected native error value")
                };
                let code = error.code().wire();
                assert_eq!(code, "BEADS_BD_UNAVAILABLE");
                assert_one_cleanup_warning(
                    &records,
                    "WARN_BEADS_STAGING_CLEANUP: could not remove staging directory staging: controlled cleanup failure",
                );
                caught
                    .call_method1("__exit__", (py.None(), py.None(), py.None()))
                    .unwrap();
            }
        });
    }
}
