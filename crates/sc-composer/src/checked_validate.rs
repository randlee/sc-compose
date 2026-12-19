//! Checked-validation outcomes independent of adapter presentation.
use crate::{
    ComposeRequest, CompositionObserver, Diagnostic, RenderCheckReport, ValidationReport,
    context_summary,
};

/// Check a validated request and retain warning, error, then extra order.
///
/// # Errors
/// Returns the typed template metadata read failure before checking output.
pub fn checked_validate_report(
    request: &ComposeRequest,
    report: &ValidationReport,
    observer: &mut dyn CompositionObserver,
    extra: Vec<Diagnostic>,
) -> Result<RenderCheckReport, crate::ComposeError> {
    checked_validate(
        request,
        &report.resolve_result.resolved_path,
        observer,
        report
            .warnings
            .iter()
            .chain(&report.errors)
            .cloned()
            .chain(extra)
            .collect(),
    )
}

/// Compose a validated request and classify its checked-render outcome.
///
/// Existing diagnostics are retained alongside rendering/checking diagnostics.
///
/// # Errors
/// Returns the typed template metadata read failure before checking output.
pub fn checked_validate(
    request: &ComposeRequest,
    resolved_path: &std::path::Path,
    observer: &mut dyn CompositionObserver,
    mut diagnostics: Vec<Diagnostic>,
) -> Result<RenderCheckReport, crate::ComposeError> {
    let meta = crate::RenderCheckMeta::for_request(request, resolved_path)?;
    Ok(match crate::compose_with_observer(request, observer) {
        Ok(result) => match crate::check_composed_output(request, &result, true) {
            Ok(_) => RenderCheckReport::RenderChecked {
                meta,
                checked_context: context_summary(&result.variable_sources),
                diagnostics,
            },
            Err(error) => {
                diagnostics.extend(error.diagnostics());
                RenderCheckReport::RenderInvalid { meta, diagnostics }
            }
        },
        Err(error) => {
            let errors = error.diagnostics();
            let context_required = errors.iter().any(|diagnostic| {
                matches!(
                    diagnostic.code,
                    crate::DiagnosticCode::ErrValMissingRequired
                        | crate::DiagnosticCode::ErrValMissingNestedField
                        | crate::DiagnosticCode::ErrValShapeMismatch
                        | crate::DiagnosticCode::ErrValArrayShapeMismatch
                        | crate::DiagnosticCode::ErrValUnboundVariable
                )
            });
            diagnostics.extend(errors);
            if context_required {
                RenderCheckReport::ContextRequired { meta, diagnostics }
            } else {
                RenderCheckReport::ContractInvalid { meta, diagnostics }
            }
        }
    })
}
