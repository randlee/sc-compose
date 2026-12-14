use crate::CommandError;
use sc_composer::{ComposeRequest, Diagnostic};

pub(crate) fn lint_request(request: &ComposeRequest) -> Result<Vec<Diagnostic>, CommandError> {
    sc_composer::lint_request(request).map_err(CommandError::compose)
}
