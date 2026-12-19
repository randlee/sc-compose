//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_error::fill`.

pub(crate) const MUST_DEFINE_ONE: &str =
    "{REPORT_CATALOG_RELATIVE_PATH} must define one or more [[report]] entries";
pub(crate) const REPORT_USES_UNSUPPORTED: &str =
    "report '{report}' uses unsupported kind '{report2}'";
pub(crate) const REPORT_FIELD_MUST: &str =
    "report '{report}' field '{field}' must be a normalized relative path";
pub(crate) const DUPLICATE_REPORT_ID: &str =
    "duplicate report id '{report}' in {REPORT_CATALOG_RELATIVE_PATH}";
pub(crate) const REPORT_ID_DOES: &str =
    "report id '{metadata}' does not match catalog id '{report}'";
pub(crate) const SMOKE_FIXTURE_MUST: &str =
    "smoke fixture {fixture_path} must remain under workspace root {workspace_root}";
pub(crate) const FAILED_TO_CANONICALIZE: &str =
    "failed to canonicalize workspace root {workspace_root}";
pub(crate) const STATE_AS: &str = "  state \"{escape_label}\" as {sanitize_node_id}";
pub(crate) const FAILED_TO_RESOLVE: &str = "failed to resolve {joined}";
pub(crate) const FAILED_TO_CREATE: &str = "failed to create {path}";
pub(crate) const FAILED_TO_RENDER: &str = "failed to render Mermaid from {absolute_spec_path}";
pub(crate) const FAILED_TO_READ: &str = "failed to read semantic spec {absolute_spec_path}";
pub(crate) const FAILED_TO_PARSE: &str = "failed to parse semantic spec {absolute_spec_path}";
pub(crate) const REPORTING_TEMPLATES_MUST: &str =
    "reporting.templates.{family} must not define both 'source' and 'path'";
pub(crate) const REPORTING_TEMPLATES_MUST_2: &str =
    "reporting.templates.{family} must define either 'source' or 'path'";
pub(crate) const REPO_TEMPLATE: &str = "repo-template/{to_forward_slash}";
pub(crate) const TEMPLATE_MUST_END: &str = "template '{file_name}' must end with .j2";
pub(crate) const ENTRYPOINT_MUST_REMAIN: &str = "entrypoint must remain under {report_root}";
pub(crate) const ARTIFACT_MUST_REMAIN_2: &str = "artifact must remain under {latest_report_root}";

pub(crate) const REPORT_CATALOG_FAILED: &str = "failed to load the report catalog";
pub(crate) const REPORT_INDEX_FAILED: &str = "failed to build the report index";
pub(crate) const REPORT_VERIFY_FAILED: &str = "failed to verify required reports";
pub(crate) const REPORT_RENDER_MANY_FAILED: &str = "failed to render the source set";
pub(crate) const REPORT_MANIFEST_FAILED: &str = "failed to publish the report manifest";
pub(crate) const REPORT_FINALIZE_FAILED: &str = "failed to finalize report outputs";
pub(crate) const REPORT_ID_INVALID: &str = "report id is invalid";
