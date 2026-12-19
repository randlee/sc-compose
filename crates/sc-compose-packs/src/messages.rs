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
pub(crate) const PACK_DIR_SYMLINK: &str = "directory symlink is not supported: {path}";
pub(crate) const PACK_NO_NAME: &str = "source has no usable name; pass an explicit name";
pub(crate) const PACK_DEST_INSIDE: &str = "destination must be outside the source directory";
pub(crate) const PACK_INVALID_NAME: &str = "invalid template pack name {name}; use a single name without path separators or a drive prefix";
pub(crate) const PACK_NOT_RENDERABLE: &str =
    "template pack {name} is not renderable because it has {count} root-level `*.j2` files";
pub(crate) const PACK_ROLLBACK_FAILED: &str = "failed to remove partial import {path}: {cleanup}";
pub(crate) const PACK_SYMLINK: &str = "symlink is not supported: {path}";
pub(crate) const PACK_NOT_REGULAR: &str = "not a regular file: {path}";
pub(crate) const PACK_STORE_REQUIRED: &str = "TemplateStore::{operation} requires {noun} store";
