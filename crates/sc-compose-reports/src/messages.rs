//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_composer::fill`.

pub(crate) const MUST_DEFINE_ONE: &str = "{0} must define one or more [[report]] entries";
pub(crate) const REPORT_USES_UNSUPPORTED: &str = "report '{0}' uses unsupported kind '{1}'";
pub(crate) const REPORT_FIELD_MUST: &str =
    "report '{0}' field '{1}' must be a normalized relative path";
pub(crate) const DUPLICATE_REPORT_ID: &str = "duplicate report id '{0}' in {1}";
pub(crate) const REPORT_ID_DOES: &str = "report id '{0}' does not match catalog id '{1}'";
pub(crate) const SMOKE_FIXTURE_MUST: &str =
    "smoke fixture {0} must remain under workspace root {1}";
pub(crate) const FAILED_TO_CANONICALIZE: &str = "failed to canonicalize workspace root {0}";
pub(crate) const STATE_AS: &str = "  state \"{0}\" as {1}";
pub(crate) const FAILED_TO_CANONICALIZE_2: &str = "failed to canonicalize workspace root {0}";
pub(crate) const FAILED_TO_RESOLVE: &str = "failed to resolve {0}";
pub(crate) const FAILED_TO_CREATE: &str = "failed to create {0}";
pub(crate) const FAILED_TO_RENDER: &str = "failed to render Mermaid from {0}";
pub(crate) const FAILED_TO_READ: &str = "failed to read semantic spec {0}";
pub(crate) const FAILED_TO_PARSE: &str = "failed to parse semantic spec {0}";
pub(crate) const REPORTING_TEMPLATES_MUST: &str =
    "reporting.templates.{0} must not define both 'source' and 'path'";
pub(crate) const REPORTING_TEMPLATES_MUST_2: &str =
    "reporting.templates.{0} must define either 'source' or 'path'";
pub(crate) const REPO_TEMPLATE: &str = "repo-template/{0}";
pub(crate) const TEMPLATE_MUST_END: &str = "template '{0}' must end with .j2";
pub(crate) const ARTIFACT_MUST_REMAIN: &str = "artifact must remain under {0}: {1}";
pub(crate) const ENTRYPOINT_MUST_REMAIN: &str = "entrypoint must remain under {0}";
pub(crate) const ARTIFACT_MUST_REMAIN_2: &str = "artifact must remain under {0}";
