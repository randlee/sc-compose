//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_composer::fill`.

pub(crate) const FAILED_TO_READ: &str = "failed to read example {0}";
pub(crate) const SAMPLE_VARS_JSON: &str = "{0}.sample-vars.json";
pub(crate) const FAILED_TO_CREATE: &str = "failed to create user template root {0}";
pub(crate) const FAILED_TO_WRITE: &str = "failed to write {0}";
pub(crate) const FAILED_TO_INSPECT: &str = "failed to inspect {0}";
pub(crate) const FAILED_TO_RESOLVE: &str = "failed to resolve template source {0}";
pub(crate) const FAILED_TO_RESOLVE_2: &str = "failed to resolve {0}";
pub(crate) const FAILED_TO_INSPECT_2: &str = "failed to inspect {0}";
pub(crate) const FAILED_TO_READ_2: &str = "failed to read {0}";
pub(crate) const FAILED_TO_ENUMERATE: &str = "failed to enumerate {0}";
pub(crate) const EXAMPLE_PACK_NAME: &str = "example pack name `{0}` is ambiguous between {1}";
pub(crate) const FAILED_TO_READ_3: &str = "failed to read {0}";
pub(crate) const FAILED_TO_PARSE: &str = "failed to parse {0}";
pub(crate) const INVALID_TEMPLATE_JSON: &str =
    "invalid template.json input_defaults key `{0}`: {1}";
pub(crate) const FAILED_TO_CREATE_2: &str = "failed to create {0}";
pub(crate) const FAILED_TO_INSPECT_3: &str = "failed to inspect {0}";
pub(crate) const FAILED_TO_CREATE_3: &str = "failed to create {0}";
pub(crate) const FAILED_TO_INSPECT_4: &str = "failed to inspect {0}";
pub(crate) const FAILED_TO_COPY: &str = "failed to copy {0} into {1}";
