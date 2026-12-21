//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_error::fill`.

pub(crate) const SAMPLE_VARS_JSON: &str = "{meta}.sample-vars.json";
pub(crate) const EXAMPLE_PACK_NAME: &str =
    "example pack name `{name}` is ambiguous between {paths}";
pub(crate) const FAILED_TO_PARSE: &str = "failed to parse {manifest_path}";
pub(crate) const INVALID_TEMPLATE_JSON: &str =
    "invalid template.json input_defaults key `{key}`: {error}";
pub(crate) const PACK_NOT_RENDERABLE: &str =
    "template pack {name} is not renderable because it has {count} root-level `*.j2` files";
pub(crate) const PACK_ROLLBACK_FAILED: &str = "failed to remove partial import {path}: {cleanup}";
