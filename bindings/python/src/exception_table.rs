//! Data-only exception class names.

/// Exception class names in registration order; `ScComposeError` is the base.
pub(crate) const EXCEPTION_NAMES: [&str; 6] = [
    "ScComposeError",
    "ScRenderError",
    "ScValidationError",
    "ScResolveError",
    "ScIncludeError",
    "ScConfigError",
];
