//! Data-only constants: the six exception class names and the class each
//! error class raises.

/// Exception class names in registration order; `ScComposeError` is the base.
pub(crate) const EXCEPTION_NAMES: [&str; 6] = [
    "ScComposeError",
    "ScRenderError",
    "ScValidationError",
    "ScResolveError",
    "ScIncludeError",
    "ScConfigError",
];

/// Index into `EXCEPTION_NAMES` per `ErrorClass` in declaration order:
/// Resolve, Include, Validation, Render, Config, Extract, Notice.
pub(crate) const CLASS_EXCEPTION: [usize; 7] = [3, 4, 2, 1, 5, 5, 0];
