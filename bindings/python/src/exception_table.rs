//! Data-only exception class names.

pub(crate) const BASE: &str = "ScComposeError";
pub(crate) const RENDER: &str = "ScRenderError";
pub(crate) const VALIDATION: &str = "ScValidationError";
pub(crate) const RESOLVE: &str = "ScResolveError";
pub(crate) const INCLUDE: &str = "ScIncludeError";
pub(crate) const CONFIG: &str = "ScConfigError";

/// Exception names in registration order.
pub(crate) const EXCEPTION_NAMES: [&str; 6] = [BASE, RENDER, VALIDATION, RESOLVE, INCLUDE, CONFIG];
