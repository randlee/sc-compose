//! Data-only: CLI exit status constants.
pub const SUCCESS: i32 = 0;
pub const DRIFT: i32 = 1;
pub const VALIDATION_OR_RENDER_FAIL: i32 = 2;
pub const USAGE_FAIL: i32 = 3;

pub(crate) const CLASS_EXIT: &[(sc_error::Class, i32)] = &[
    (sc_error::standard::INTERNAL, VALIDATION_OR_RENDER_FAIL),
    (sc_error::standard::ARGUMENT, USAGE_FAIL),
    (sc_error::standard::IO, USAGE_FAIL),
    (sc_error::standard::USAGE, USAGE_FAIL),
    (sc_composer::codes::RESOLVE, USAGE_FAIL),
    (sc_composer::codes::CONFIG, USAGE_FAIL),
    (sc_composer::codes::INCLUDE, VALIDATION_OR_RENDER_FAIL),
    (sc_composer::codes::VALIDATION, VALIDATION_OR_RENDER_FAIL),
    (sc_composer::codes::RENDER, VALIDATION_OR_RENDER_FAIL),
    (sc_composer::codes::EXTRACT, VALIDATION_OR_RENDER_FAIL),
    (sc_composer::codes::NOTICE, SUCCESS),
    (sc_composer_beads::codes::REQUEST, USAGE_FAIL),
    (
        sc_composer_beads::codes::EXECUTION,
        VALIDATION_OR_RENDER_FAIL,
    ),
    (sc_composer_beads::codes::ADAPTER, VALIDATION_OR_RENDER_FAIL),
    (sc_compose_config::codes::NOTICE, SUCCESS),
];
