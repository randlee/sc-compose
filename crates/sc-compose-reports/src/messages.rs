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
pub(crate) const REPORT_WRITE_FAILED: &str = "failed to write {path}";
pub(crate) const REPORT_CATALOG_READ: &str = "failed to read report catalog {path}";
pub(crate) const REPORT_CATALOG_PARSE: &str = "failed to parse report catalog {path}";
pub(crate) const REPORT_CATALOG_OUTPUT: &str = "invalid report catalog output";
pub(crate) const REPORT_TEMPLATE_FAMILY: &str =
    "unknown shared template family '{family}'; supported families: {supported}";
pub(crate) const REPORT_TEMPLATE_READ: &str = "failed to read report template {path}";
pub(crate) const REPORT_TEMPLATE_PATH: &str = "invalid report template path {path}: {message}";
pub(crate) const REPORT_TIME_FORMAT: &str = "failed to format report timestamp";
pub(crate) const REPORT_OUTPUT_PATH: &str = "invalid report output path {path}: {message}";
pub(crate) const REPORT_COPY_ARTIFACT: &str = "failed to copy report artifact {from} to {to}";
pub(crate) const REPORT_SERIALIZE_METADATA: &str = "failed to serialize report metadata";
pub(crate) const RENDER_MANY_GLOB: &str = "invalid source glob '{glob}'";
pub(crate) const RENDER_MANY_WALK: &str = "failed to walk source glob '{glob}'";
pub(crate) const RENDER_MANY_PATH: &str = "invalid render-many path {path}";
pub(crate) const RENDER_MANY_ROOT: &str =
    "failed to canonicalize render-many workspace root {path}";
pub(crate) const RENDER_MANY_DUPLICATE: &str = "multiple sources produce report output {path}";
pub(crate) const RENDER_MANY_SERIALIZE: &str = "failed to serialize render-many manifest";
pub(crate) const RENDER_MANY_SOURCE: &str = "failed to render source entry {source_path}";
pub(crate) const RENDER_MANY_ENTRY: &str = "failed to load render-many source entry";
pub(crate) const RENDER_MANY_TEMPLATE: &str = "failed to resolve render-many template";
pub(crate) const INDEX_READ_METADATA: &str = "failed to read report metadata {path}";
pub(crate) const INDEX_PARSE_METADATA: &str = "failed to parse report metadata {path}";
pub(crate) const INDEX_OUTPUT: &str = "invalid report output {path}";
pub(crate) const INDEX_INVALID_METADATA: &str = "invalid report metadata {path}: {message}";
pub(crate) const INDEX_INSPECT: &str = "failed to inspect report evidence {path}";
pub(crate) const INDEX_MISSING_EVIDENCE: &str =
    "missing required report evidence for {report_id}: {paths}";
pub(crate) const SOURCE_ENTRY_READ: &str = "failed to read source entry {path}";
pub(crate) const SOURCE_ENTRY_METADATA: &str = "invalid metadata in {path}";
pub(crate) const MANIFEST_TIME_FORMAT: &str = "failed to format publish-manifest timestamp";
pub(crate) const MANIFEST_ARTIFACT: &str =
    "invalid publish-manifest artifact path for {report_id} {path}";
pub(crate) const MANIFEST_ARCHIVE_ROOT: &str = "failed to inspect archive root {path}";
pub(crate) const MANIFEST_SERIALIZE: &str = "failed to serialize publish manifest";
pub(crate) const SPEC_PARSE_TOML: &str = "failed to parse semantic spec TOML";
pub(crate) const SPEC_UNSUPPORTED_KIND: &str = "unsupported semantic spec kind '{kind}'";
pub(crate) const SPEC_SERIALIZE_JSON: &str = "failed to serialize semantic spec JSON";
