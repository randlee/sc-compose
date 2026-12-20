//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_error::fill`.

pub(crate) const FAILED_TO_READ: &str = "failed to read example {meta}";
pub(crate) const SAMPLE_VARS_JSON: &str = "{meta}.sample-vars.json";
pub(crate) const FAILED_TO_CREATE: &str = "failed to create user template root {source_dir}";
pub(crate) const FAILED_TO_WRITE: &str = "failed to write {readme}";
pub(crate) const FAILED_TO_INSPECT: &str = "failed to inspect {source}";
pub(crate) const FAILED_TO_RESOLVE: &str = "failed to resolve template source {source}";
pub(crate) const FAILED_TO_RESOLVE_2: &str = "failed to resolve {source_dir}";
pub(crate) const FAILED_TO_READ_2: &str = "failed to read {path}";
pub(crate) const FAILED_TO_ENUMERATE: &str = "failed to enumerate {path}";
pub(crate) const EXAMPLE_PACK_NAME: &str =
    "example pack name `{name}` is ambiguous between {paths}";
pub(crate) const FAILED_TO_PARSE: &str = "failed to parse {manifest_path}";
pub(crate) const INVALID_TEMPLATE_JSON: &str =
    "invalid template.json input_defaults key `{key}`: {error}";
pub(crate) const FAILED_TO_CREATE_2: &str = "failed to create {destination}";
pub(crate) const FAILED_TO_COPY: &str = "failed to copy {source} into {context}";
