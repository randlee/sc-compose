//! Data-only constants: error and diagnostic message templates. `{name}`
//! placeholders are filled by `sc_error::fill`.

pub(crate) const EXPECTED_RENDER_CONTEXTS: &str =
    "expected {parsed} render contexts for {parsed2} passes, got {contexts}";
pub(crate) const RENDER_CONTEXT_PASS: &str =
    "render context pass {context_pass_number} does not match header pass {header_pass_number}";
pub(crate) const FAILED_TO_CANONICALIZE: &str = "failed to canonicalize workspace root: {root}";
pub(crate) const FAILED_TO_CREATE: &str = "failed to create prompts dir: {prompts_dir}";
pub(crate) const FAILED_TO_UPDATE: &str = "failed to update gitignore: {gitignore}";
pub(crate) const FAILED_TO_READ: &str = "failed to read text file: {path}";
pub(crate) const FAILED_TO_SCAN: &str = "failed to scan templates in {error}";
pub(crate) const WRITE_TEMPLATE_LINT: &str = "write template lint {kind} report: {path}";
pub(crate) const DOCTYPE_HTML_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint {escape}</title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd>{escape2}</dd><dt>Status</dt><dd class=\"{escape3}\">{escape4}</dd><dt>Findings</dt><dd>{count}</dd><dt>Raw payload</dt><dd><a href=\"{escape5}\">{escape6}</a></dd></dl><h2>Diagnostics</h2><pre>{escape7}</pre><h2>Findings</h2><pre>{escape8}</pre><details><summary>Full JSON envelope</summary><pre>{escape9}</pre></details></body></html>";
pub(crate) const ALL_REQUIRES_EXACTLY: &str =
    "--all requires exactly {count} --pass N groups for this template, got {request}";
pub(crate) const FAILED_TO_READ_2: &str = "failed to read template metadata {template}";
pub(crate) const AFTER_RENDER_PASS: &str = "{diagnostic} (after render pass {pass_number})";
pub(crate) const EXPLICIT_CALLER_VALUES: &str = "{explicit} explicit caller values{format_context_names}; {environment} environment values{format_context_names2}; {template_pack_defaults} template-pack defaults{format_context_names3}; {root_defaults} root frontmatter defaults{format_context_names4}; {included_defaults} included frontmatter defaults{format_context_names5}";
pub(crate) const UNDEFINED_VARIABLE: &str = "undefined variable: {expression}{location}";
pub(crate) const UNDEFINED_VALUE: &str = "undefined value{location}";
pub(crate) const FAILED_TO_CANONICALIZE_2: &str = "failed to canonicalize root: {root_path}";
pub(crate) const FAILED_TO_EDIT: &str = "failed to edit template: {path}";
pub(crate) const INVALID_TEMPLATE_INIT: &str = "invalid template-init variable `{name}`: {error}";
pub(crate) const VALUES_NOT_FOUND: &str =
    "values not found in file: {missing}. Check for typos or differences in whitespace/encoding.";
pub(crate) const VALUES_COULD_NOT: &str = "values could not be substituted without overlap: {unavailable}. Check for typos, duplicate literal assignments, or overlapping replacements.";
pub(crate) const ENVIRONMENT_VARIABLE: &str = "environment variable `{name}`";
pub(crate) const IS_NOT_VALID: &str = "{label} is not valid Unicode: `{invalid}`";
pub(crate) const INVALID_ENVIRONMENT_DERIVED: &str =
    "invalid environment-derived variable `{suffix}`: {error}";
pub(crate) const INVALID_VAR_NAME: &str = "invalid `--var` name `{key}`: {error}";
pub(crate) const DEPLOYED_FILE_NOT: &str = "deployed file not found: {deployed_path}";
pub(crate) const DEPLOYED_FILE_IS: &str = "deployed file is not valid UTF-8 text: {deployed_path}";
pub(crate) const FAILED_TO_READ_3: &str = "failed to read deployed file: {deployed_path}";
pub(crate) const INVALID_BUILTIN_OVERRIDE: &str = "invalid builtin override `{name}`";
pub(crate) const USE_ONE_OF: &str = "use one of {BUILTIN_VARIABLE_NAMES}";
pub(crate) const FAILED_TO_WRITE: &str = "failed to write {output}";
pub(crate) const FAILED_TO_OPEN: &str = "failed to open {output}";
pub(crate) const FAILED_TO_INSPECT: &str = "failed to inspect append target {output}";
pub(crate) const FAILED_TO_PARSE: &str =
    "failed to parse checked JSON from template {template_path}";
pub(crate) const FAILED_TO_APPEND: &str = "failed to append JSON record; rollback also failed ({rollback_error}); a partial last line may remain; inspect and restore the append target {escape_human_text}";
pub(crate) const FAILED_TO_READ_4: &str = "failed to read {output}";
pub(crate) const FAILED_TO_HASH: &str = "failed to hash template {path}: {error}";
pub(crate) const TEMPLATE_FILE_IS: &str = "template file is not valid UTF-8: {path}";
pub(crate) const RESOLVED_INCLUDE_MANIFEST: &str = "resolved include manifest is invalid: {error}";
pub(crate) const CANNOT_DERIVE_A: &str = "cannot derive a canonical source for {path}";
pub(crate) const ALLOWED_ROOT: &str = "allowed-root-{index}";
pub(crate) const INCLUDE_PATH_IS: &str =
    "include path is outside the configured source roots: {path}";
pub(crate) const INVALID_CANONICAL_INCLUDE: &str = "invalid canonical include source: {error}";
pub(crate) const INCLUDE_PATH_ESCAPES: &str = "include path escapes confinement root: {escape}";
pub(crate) const FAILED_TO_READ_5: &str = "failed to read var-file {path}";
pub(crate) const JSON_INTEGER_IS: &str = "JSON integer {value} is outside the representable range";
pub(crate) const UNSUPPORTED_YAML_MERGE: &str = "unsupported YAML merge key `<<` at line {line}, column {column}; expand the mapping explicitly to preserve inherited fields";
pub(crate) const INVALID_VAR_FILE: &str = "invalid var-file key `{key}`: {error}";
pub(crate) const INVALID_VAR_FILE_2: &str = "invalid var-file value for `{key}`: {error}";
pub(crate) const DUPLICATE_ENTRY_WITH: &str = "duplicate entry with key {key}";
pub(crate) const INVALID_FRONTMATTER_VARIABLE: &str = "invalid frontmatter variable name: {error}";
pub(crate) const INVALID_FRONTMATTER_VARIABLE_2: &str =
    "invalid frontmatter {section_name} variable name: {error}";
pub(crate) const DUPLICATE_EXPLICIT_PASS: &str =
    "duplicate explicit pass number in stacked frontmatter: {frontmatter}";
pub(crate) const FAILED_TO_PARSE_2: &str =
    "failed to parse YAML frontmatter block starting at line {block_line}: {error}";
pub(crate) const PATH_IS_MISSING: &str =
    "{name} path {path} is missing {missing_key_kind} key {key}";
pub(crate) const INPUT_IS_BYTES: &str =
    "{format} {label} input is {source} bytes; maximum is {maximum_bytes} bytes";
pub(crate) const JSON_TEMPLATE_IS: &str =
    "JSON template is not a supported known document: {message}";
pub(crate) const JSON_PARSER_REJECTED: &str = "JSON parser rejected rendered input: {message}";
pub(crate) const JSON_TEMPLATE_CONTAINS: &str = "JSON template contains trailing input: {error}";
pub(crate) const JSON_RENDERED_INPUT: &str = "JSON rendered input contains trailing input: {error}";
pub(crate) const JSON_NESTING_DEPTH: &str =
    "JSON nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH}";
pub(crate) const DUPLICATE_INCLUDE_VARIABLE: &str = "duplicate include variable: {variable}";
pub(crate) const DUPLICATE_EXCLUDE_VARIABLE: &str = "duplicate exclude variable: {variable}";
pub(crate) const VARIABLE_APPEARS_IN: &str =
    "variable appears in both include and exclude filters: {variable}";
pub(crate) const VARIABLE_HAS_MULTIPLE: &str =
    "variable has multiple structural occurrences: {occurrence}";
pub(crate) const TEMPLATE_FRONTMATTER_IS: &str = "{label} template frontmatter is invalid: {error}";
pub(crate) const RAW_TEXT_TEMPLATE: &str = "raw-text template frontmatter is invalid: {error}";
pub(crate) const CANDIDATE_BYTES: &str = "{message} (candidate bytes {span}..{span2})";
pub(crate) const EXTRACTION_DOES_NOT: &str =
    "{label} extraction does not support Jinja statements or comments";
pub(crate) const STRING_CHANGED_TYPE: &str = "{format} string {kind} changed type";
pub(crate) const VALUE_DOES_NOT: &str = "{format} value does not match the known template";
pub(crate) const KEYS_DO_NOT: &str = "{format} {format2} keys do not match the known template";
pub(crate) const LENGTH_DOES_NOT: &str = "{format} {kind} length does not match the known template";
pub(crate) const EXTRACTION_EXCEEDED_THE: &str =
    "{format} extraction exceeded the maximum of {maximum} occurrences";
pub(crate) const PLACEHOLDERS_IN_KEYS: &str = "{description}; placeholders in keys are unsupported";
pub(crate) const TOML_NESTING_DEPTH: &str =
    "TOML nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH}";
pub(crate) const TOML_TEMPLATE_IS: &str =
    "TOML template is not a supported known document: {message}";
pub(crate) const TOML_PARSER_REJECTED: &str = "TOML parser rejected rendered input: {message}";
pub(crate) const TEMPLATE_FRONTMATTER_IS_2: &str = "template frontmatter is not supported: {error}";
pub(crate) const STRIPPED_RENDERED_XML: &str =
    "stripped rendered XML preamble bytes 0..{prefix} (line {prefix2}, column {prefix3})";
pub(crate) const VARIABLE_OCCURRENCE_WAS: &str =
    "variable occurrence was not observed in rendered XML: {variable}";
pub(crate) const RENDERED_XML_ELEMENT: &str =
    "rendered XML element does not match template structure: expected {template}, found {rendered}";
pub(crate) const RENDERED_XML_ATTRIBUTES: &str =
    "rendered XML attributes do not match template element {template}";
pub(crate) const RENDERED_XML_CHILD: &str =
    "rendered XML child structure does not match template element {template}";
pub(crate) const RENDERED_XML_NODE: &str =
    "rendered XML node structure does not match template element {template}";
pub(crate) const XML_EXTRACTION_EXCEEDED: &str =
    "XML extraction exceeded the maximum of {MAX_XML_OCCURRENCES} occurrences";
pub(crate) const XML_PARSER_REJECTED: &str = "XML parser rejected input: {error}";
pub(crate) const INVALID_XML_ENTITY: &str = "invalid XML entity: {error}";
pub(crate) const INVALID_XML_TEXT: &str = "invalid XML text: {error}";
pub(crate) const INVALID_XML_TEXT_2: &str = "invalid XML text entity: {error}";
pub(crate) const INVALID_XML_CDATA: &str = "invalid XML CDATA: {error}";
pub(crate) const XML_NAME_IS: &str = "XML name is not valid UTF-8: {error}";
pub(crate) const INVALID_XML_ATTRIBUTE: &str = "invalid XML attribute: {error}";
pub(crate) const INVALID_XML_ATTRIBUTE_2: &str = "invalid XML attribute value: {error}";
pub(crate) const XML_NESTING_DEPTH: &str =
    "XML nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH}";
pub(crate) const YAML_NESTING_DEPTH: &str =
    "YAML nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH}";
pub(crate) const DUPLICATE_YAML_MAPPING: &str = "duplicate YAML mapping key: {key}";
pub(crate) const YAML_TEMPLATE_IS: &str =
    "YAML template is not a supported known document: {message}";
pub(crate) const YAML_PARSER_REJECTED: &str = "YAML parser rejected rendered input: {message}";
pub(crate) const OF_THE_PASS: &str = "{located}:{located2} of the pass {pass} input";

/// Context for duplicate keys discovered in structured extraction input.
pub(crate) const DUPLICATE_KEY_IN_EXTRACTED_INPUT: &str = "duplicate key in extracted input: {key}";
