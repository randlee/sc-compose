//! Single-pass composition with caller-supplied expression delimiters.

use crate::{ComposeError, ComposeRequest, ComposeResult, CompositionObserver};

/// Compose with custom expression delimiters and emit observer callbacks.
///
/// Uses the standard composition context, including filename-only
/// `TEMPLATE_NAME` and defaults from included templates.
///
/// # Errors
/// Returns [`ComposeError`] for resolution, expansion, validation, or rendering failures.
pub fn compose_with_delimiters(
    request: &ComposeRequest,
    open: &str,
    close: &str,
    observer: &mut dyn CompositionObserver,
) -> Result<ComposeResult, ComposeError> {
    crate::composer::compose_request(request, observer, None, Some((open, close)))
}
