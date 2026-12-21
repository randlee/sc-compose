//! Data-only exception class names.

pub(crate) const BASE: &str = "ScComposeError";
pub(crate) const RENDER: &str = "ScRenderError";
pub(crate) const VALIDATION: &str = "ScValidationError";
pub(crate) const RESOLVE: &str = "ScResolveError";
pub(crate) const INCLUDE: &str = "ScIncludeError";
pub(crate) const CONFIG: &str = "ScConfigError";

/// Exception names in registration order.
pub(crate) const EXCEPTION_NAMES: [&str; 6] = [BASE, RENDER, VALIDATION, RESOLVE, INCLUDE, CONFIG];

/// Effective error classes and their Python exception names.
pub const CLASS_EXCEPTION: &[(sc_error::Class, &str)] = &[
    (sc_error::standard::INTERNAL, BASE),
    (sc_error::standard::ARGUMENT, BASE),
    (sc_error::standard::IO, BASE),
    (sc_error::standard::USAGE, BASE),
    (sc_composer::codes::RESOLVE, RESOLVE),
    (sc_composer::codes::INCLUDE, INCLUDE),
    (sc_composer::codes::VALIDATION, VALIDATION),
    (sc_composer::codes::RENDER, RENDER),
    (sc_composer::codes::CONFIG, CONFIG),
    (sc_composer::codes::EXTRACT, CONFIG),
    (sc_composer::codes::NOTICE, BASE),
    (sc_compose_config::codes::NOTICE, BASE),
];
