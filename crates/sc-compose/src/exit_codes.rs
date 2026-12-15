//! Data-only: CLI exit status constants.
pub const SUCCESS: i32 = 0;
pub const DRIFT: i32 = 1;
pub const VALIDATION_OR_RENDER_FAIL: i32 = 2;
pub const USAGE_FAIL: i32 = 3;

/// Exit status per `ErrorClass` in declaration order: Resolve, Include,
/// Validation, Render, Config, Extract, Notice.
pub const CLASS_EXIT: [i32; 7] = [
    USAGE_FAIL,
    VALIDATION_OR_RENDER_FAIL,
    VALIDATION_OR_RENDER_FAIL,
    VALIDATION_OR_RENDER_FAIL,
    USAGE_FAIL,
    VALIDATION_OR_RENDER_FAIL,
    SUCCESS,
];
