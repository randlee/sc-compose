//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_composer::fill`.

pub(crate) const EXPECTED_RENDER_CONTEXTS: &str =
    "expected {0} render contexts for {1} passes, got {2}";
pub(crate) const RENDER_CONTEXT_PASS: &str =
    "render context pass {0} does not match header pass {1}";
pub(crate) const FAILED_TO_CANONICALIZE: &str = "failed to canonicalize workspace root: {0}";
pub(crate) const FAILED_TO_CREATE: &str = "failed to create prompts dir: {0}";
pub(crate) const FAILED_TO_UPDATE: &str = "failed to update gitignore: {0}";
pub(crate) const FAILED_TO_READ: &str = "failed to read text file: {0}";
pub(crate) const FAILED_TO_SCAN: &str = "failed to scan templates in {0}";
pub(crate) const WRITE_TEMPLATE_LINT: &str = "write template lint {0} report: {1}";
pub(crate) const DOCTYPE_HTML_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint {0}</title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd>{1}</dd><dt>Status</dt><dd class=\"{2}\">{3}</dd><dt>Findings</dt><dd>{4}</dd><dt>Raw payload</dt><dd><a href=\"{5}\">{6}</a></dd></dl><h2>Diagnostics</h2><pre>{7}</pre><h2>Findings</h2><pre>{8}</pre><details><summary>Full JSON envelope</summary><pre>{9}</pre></details></body></html>";
pub(crate) const ALL_REQUIRES_EXACTLY: &str =
    "--all requires exactly {0} --pass N groups for this template, got {1}";
pub(crate) const FAILED_TO_READ_2: &str = "failed to read template metadata {0}";
pub(crate) const AFTER_RENDER_PASS: &str = "{0} (after render pass {1})";
pub(crate) const RENDERED_JSON_EXCEEDS: &str = "rendered JSON exceeds the maximum nesting depth of {0} at line {1}, column {2}, byte offset {3}";
pub(crate) const RENDERED_JSON_IS: &str =
    "rendered JSON is invalid at line {0}, column {1}, byte offset {2}";
pub(crate) const EXPLICIT_CALLER_VALUES: &str = "{0} explicit caller values{1}; {2} environment values{3}; {4} template-pack defaults{5}; {6} root frontmatter defaults{7}; {8} included frontmatter defaults{9}";
pub(crate) const UNDEFINED_VARIABLE: &str = "undefined variable: {0}{1}";
pub(crate) const UNDEFINED_VALUE: &str = "undefined value{0}";
pub(crate) const FAILED_TO_CANONICALIZE_2: &str = "failed to canonicalize root: {0}";
pub(crate) const TEMPLATE_PATH_ESCAPES: &str = "template path escapes configured roots: {0}";
pub(crate) const FAILED_TO_EDIT: &str = "failed to edit template: {0}";
pub(crate) const INVALID_TEMPLATE_INIT: &str = "invalid template-init variable `{0}`: {1}";
pub(crate) const VALUES_NOT_FOUND: &str =
    "values not found in file: {0}. Check for typos or differences in whitespace/encoding.";
pub(crate) const VALUES_COULD_NOT: &str = "values could not be substituted without overlap: {0}. Check for typos, duplicate literal assignments, or overlapping replacements.";
pub(crate) const QUOTED_JSON_PLACEHOLDER: &str = "quoted JSON placeholder `{0}` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md";
pub(crate) const QUOTED_JSON_PLACEHOLDER_2: &str = "quoted JSON placeholder `{0}` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field";
pub(crate) const FAILED_TO_SCAN_2: &str = "failed to scan templates in {0}";
pub(crate) const ENVIRONMENT_VARIABLE: &str = "environment variable `{0}`";
pub(crate) const IS_NOT_VALID: &str = "{0} is not valid Unicode: `{1}`";
pub(crate) const INVALID_ENVIRONMENT_DERIVED: &str =
    "invalid environment-derived variable `{0}`: {1}";
pub(crate) const INVALID_VAR_NAME: &str = "invalid `--var` name `{0}`: {1}";
pub(crate) const DEPLOYED_FILE_NOT: &str = "deployed file not found: {0}";
pub(crate) const DEPLOYED_FILE_IS: &str = "deployed file is not valid UTF-8 text: {0}";
pub(crate) const FAILED_TO_READ_3: &str = "failed to read deployed file: {0}";
pub(crate) const INVALID_BUILTIN_OVERRIDE: &str = "invalid builtin override `{0}`";
pub(crate) const USE_ONE_OF: &str = "use one of {0}";
pub(crate) const FAILED_TO_WRITE: &str = "failed to write {0}";
pub(crate) const FAILED_TO_WRITE_2: &str = "failed to write {0}";
pub(crate) const FAILED_TO_OPEN: &str = "failed to open {0}";
pub(crate) const FAILED_TO_INSPECT: &str = "failed to inspect append target {0}";
pub(crate) const FAILED_TO_PARSE: &str = "failed to parse checked JSON from template {0}";
pub(crate) const FAILED_TO_APPEND: &str = "failed to append JSON record; rollback also failed ({0}); a partial last line may remain; inspect and restore the append target {1}";
pub(crate) const FAILED_TO_READ_4: &str = "failed to read {0}";
pub(crate) const INCLUDE_DEPTH_EXCEEDED: &str = "include depth exceeded maximum of {0}";
pub(crate) const INCLUDE_CYCLE_DETECTED: &str = "include cycle detected at {0}";
pub(crate) const CACHED_INCLUDE_SOURCE: &str = "cached include source is unavailable: {0}";
pub(crate) const FAILED_TO_HASH: &str = "failed to hash template {0}: {1}";
pub(crate) const TEMPLATE_FILE_IS: &str = "template file is not valid UTF-8: {0}";
pub(crate) const RESOLVED_INCLUDE_MANIFEST: &str = "resolved include manifest is invalid: {0}";
pub(crate) const CANNOT_DERIVE_A: &str = "cannot derive a canonical source for {0}";
pub(crate) const ALLOWED_ROOT: &str = "allowed-root-{0}";
pub(crate) const INCLUDE_PATH_IS: &str = "include path is outside the configured source roots: {0}";
pub(crate) const INVALID_CANONICAL_INCLUDE: &str = "invalid canonical include source: {0}";
pub(crate) const INCLUDE_PATH_ESCAPES: &str = "include path escapes confinement root: {0}";
pub(crate) const FAILED_TO_READ_5: &str = "failed to read var-file {0}";
pub(crate) const JSON_INTEGER_IS: &str = "JSON integer {0} is outside the representable range";
pub(crate) const UNSUPPORTED_YAML_MERGE: &str = "unsupported YAML merge key `<<` at line {0}, column {1}; expand the mapping explicitly to preserve inherited fields";
pub(crate) const INVALID_VAR_FILE: &str = "invalid var-file key `{0}`: {1}";
pub(crate) const INVALID_VAR_FILE_2: &str = "invalid var-file value for `{0}`: {1}";
pub(crate) const DUPLICATE_ENTRY_WITH: &str = "duplicate entry with key {0}";
pub(crate) const INVALID_FRONTMATTER_VARIABLE: &str = "invalid frontmatter variable name: {0}";
pub(crate) const INVALID_FRONTMATTER_VARIABLE_2: &str =
    "invalid frontmatter {0} variable name: {1}";
pub(crate) const DUPLICATE_EXPLICIT_PASS: &str =
    "duplicate explicit pass number in stacked frontmatter: {0}";
pub(crate) const FAILED_TO_PARSE_2: &str =
    "failed to parse YAML frontmatter block starting at line {0}: {1}";
pub(crate) const UNKNOWN_FRONTMATTER_KEY: &str =
    "unknown frontmatter key `{0}` is ignored; put custom data under `metadata`";
pub(crate) const PATH_IS_MISSING: &str = "{0} path {1} is missing {2} key {3}";
pub(crate) const INPUT_IS_BYTES: &str = "{0} {1} input is {2} bytes; maximum is {3} bytes";
pub(crate) const JSON_TEMPLATE_IS: &str = "JSON template is not a supported known document: {0}";
pub(crate) const JSON_PARSER_REJECTED: &str = "JSON parser rejected rendered input: {0}";
pub(crate) const JSON_TEMPLATE_CONTAINS: &str = "JSON template contains trailing input: {0}";
pub(crate) const JSON_RENDERED_INPUT: &str = "JSON rendered input contains trailing input: {0}";
pub(crate) const JSON_NESTING_DEPTH: &str = "JSON nesting depth exceeds the maximum of {0}";
pub(crate) const DUPLICATE_INCLUDE_VARIABLE: &str = "duplicate include variable: {0}";
pub(crate) const DUPLICATE_EXCLUDE_VARIABLE: &str = "duplicate exclude variable: {0}";
pub(crate) const VARIABLE_APPEARS_IN: &str =
    "variable appears in both include and exclude filters: {0}";
pub(crate) const VARIABLE_HAS_MULTIPLE: &str = "variable has multiple structural occurrences: {0}";
pub(crate) const TEMPLATE_FRONTMATTER_IS: &str = "{0} template frontmatter is invalid: {1}";
pub(crate) const RAW_TEXT_TEMPLATE: &str = "raw-text template frontmatter is invalid: {0}";
pub(crate) const CANDIDATE_BYTES: &str = "{0} (candidate bytes {1}..{2})";
pub(crate) const EXTRACTION_DOES_NOT: &str =
    "{0} extraction does not support Jinja statements or comments";
pub(crate) const STRING_CHANGED_TYPE: &str = "{0} string {1} changed type";
pub(crate) const VALUE_DOES_NOT: &str = "{0} value does not match the known template";
pub(crate) const KEYS_DO_NOT: &str = "{0} {1} keys do not match the known template";
pub(crate) const LENGTH_DOES_NOT: &str = "{0} {1} length does not match the known template";
pub(crate) const EXTRACTION_EXCEEDED_THE: &str =
    "{0} extraction exceeded the maximum of {1} occurrences";
pub(crate) const PLACEHOLDERS_IN_KEYS: &str = "{0}; placeholders in keys are unsupported";
pub(crate) const TOML_NESTING_DEPTH: &str = "TOML nesting depth exceeds the maximum of {0}";
pub(crate) const TOML_TEMPLATE_IS: &str = "TOML template is not a supported known document: {0}";
pub(crate) const TOML_PARSER_REJECTED: &str = "TOML parser rejected rendered input: {0}";
pub(crate) const TOML_NESTING_DEPTH_2: &str = "TOML nesting depth exceeds the maximum of {0}";
pub(crate) const TEMPLATE_FRONTMATTER_IS_2: &str = "template frontmatter is not supported: {0}";
pub(crate) const STRIPPED_RENDERED_XML: &str =
    "stripped rendered XML preamble bytes 0..{0} (line {1}, column {2})";
pub(crate) const VARIABLE_OCCURRENCE_WAS: &str =
    "variable occurrence was not observed in rendered XML: {0}";
pub(crate) const RENDERED_XML_ELEMENT: &str =
    "rendered XML element does not match template structure: expected {0}, found {1}";
pub(crate) const RENDERED_XML_ATTRIBUTES: &str =
    "rendered XML attributes do not match template element {0}";
pub(crate) const RENDERED_XML_CHILD: &str =
    "rendered XML child structure does not match template element {0}";
pub(crate) const RENDERED_XML_NODE: &str =
    "rendered XML node structure does not match template element {0}";
pub(crate) const XML_EXTRACTION_EXCEEDED: &str =
    "XML extraction exceeded the maximum of {0} occurrences";
pub(crate) const XML_PARSER_REJECTED: &str = "XML parser rejected input: {0}";
pub(crate) const INVALID_XML_ENTITY: &str = "invalid XML entity: {0}";
pub(crate) const INVALID_XML_ENTITY_2: &str = "invalid XML entity: {0}";
pub(crate) const INVALID_XML_TEXT: &str = "invalid XML text: {0}";
pub(crate) const INVALID_XML_TEXT_2: &str = "invalid XML text entity: {0}";
pub(crate) const INVALID_XML_CDATA: &str = "invalid XML CDATA: {0}";
pub(crate) const XML_NAME_IS: &str = "XML name is not valid UTF-8: {0}";
pub(crate) const INVALID_XML_ATTRIBUTE: &str = "invalid XML attribute: {0}";
pub(crate) const INVALID_XML_ATTRIBUTE_2: &str = "invalid XML attribute value: {0}";
pub(crate) const XML_NESTING_DEPTH: &str = "XML nesting depth exceeds the maximum of {0}";
pub(crate) const YAML_NESTING_DEPTH: &str = "YAML nesting depth exceeds the maximum of {0}";
pub(crate) const DUPLICATE_YAML_MAPPING: &str = "duplicate YAML mapping key: {0}";
pub(crate) const YAML_TEMPLATE_IS: &str = "YAML template is not a supported known document: {0}";
pub(crate) const YAML_PARSER_REJECTED: &str = "YAML parser rejected rendered input: {0}";
pub(crate) const YAML_NESTING_DEPTH_2: &str = "YAML nesting depth exceeds the maximum of {0}";
pub(crate) const YAML_NESTING_DEPTH_3: &str = "YAML nesting depth exceeds the maximum of {0}";
pub(crate) const OF_THE_PASS: &str = "{0}:{1} of the pass {2} input";
pub(crate) const DUPLICATE_FRONTMATTER_VARIABLE: &str =
    "duplicate frontmatter variable declaration: {0}";
pub(crate) const UNDECLARED_REFERENCED_TOKEN: &str = "undeclared referenced token: {0}";
pub(crate) const LEGACY_JSON_ESCAPE: &str =
    "legacy JSON escape mode requires a string value for quoted placeholder `{0}`";
pub(crate) const INCLUDED_TEMPLATE_JSON: &str = "included template JSON escape mode conflicts with root: root `{0}` uses effective mode `{1}`, but included template `{2}` declares `{3}`; included templates must match the root mode";
pub(crate) const UNBOUND_VARIABLE: &str = "unbound variable: {0}";
pub(crate) const EXTRA_PROVIDED_VARIABLE: &str = "extra provided variable: {0}";
pub(crate) const ROOT_TEMPLATE_HAS: &str =
    "root template has no frontmatter; run `sc-compose frontmatter-init {0}`";
pub(crate) const INCLUDED_FILE_HAS: &str =
    "included file has no frontmatter; run `sc-compose frontmatter-init {0}`";
pub(crate) const VARIABLE_NOT_PROVIDED: &str = "variable {0} not provided, using default: {1}";
pub(crate) const MISSING_REQUIRED_VARIABLE: &str = "missing required variable: {0}";
pub(crate) const MISSING_REQUIRED_NESTED: &str = "missing required nested field: {0}";
pub(crate) const REQUIRED_NESTED_FIELD: &str =
    "required nested field path {0} expected an object at {1}";

/// Context for duplicate keys discovered in structured extraction input.
pub(crate) const DUPLICATE_KEY_IN_EXTRACTED_INPUT: &str = "duplicate key in extracted input: {0}";
