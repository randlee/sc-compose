# Message templates: positional `{N}` to named `{name}` (phase aa, wave 2)

Why: `sc_error::fill` (ADR-0029 D1) fills only `{identifier}` placeholders, binding distinct names to its arguments in order of first appearance; `{0}` is not an identifier and is copied literally. `sc_composer::fill` (positional) is deleted by w2_7, so every converted site would print `{0}`. ADR-0029 fixes named placeholders, so `fill` is not extended: the templates change.

Rule (mechanical, one rename inside each string; call sites keep the same arguments in the same order):
1. Every `{N}` in a const of the five files below becomes `{name}`, the name in the "new" column. A name is any identifier unique within the const (mostly the `<arg>` sample name of the const's row in the crate's `messages_tests.rs` ROWS table; the beads file has no such table and its names are written here; a few CLI names are renamed for readability). The name never has to match the call-site expression, because `fill` binds by order of first appearance. In every template the first appearances run in order 0, 1, 2, so first-appearance binding gives each name the argument it had (checked by script on develop 7ab93a75 for all 180 rows).
2. No other text changes. Consts without `{N}` are untouched. Braces that are not placeholders (the `{1,32}` and `{1,64}` regex text in beads `error/messages.rs`) are not templates and stay.
3. Each file is an excluded data file (sc-lint.toml); the rows cost no production line.
4. Test (per crate, deterministic): the crate's existing `messages_tests.rs` table test `templates_render_their_former_format_output` calls `sc_error::fill` instead of the old fill, its third column (the text the former `format!` produced) is unchanged, and it additionally asserts `!rendered.contains('{')` for every row; the composer table gains a row for `DUPLICATE_KEY_IN_EXTRACTED_INPUT`. sc-composer-beads gains the same table test for its 13 rows in the new file `crates/sc-composer-beads/src/error/messages_tests.rs` (`#[cfg(test)] mod messages_tests;` beside `mod code_table_tests;` in error.rs), each row `(CONST, sample args, expected text)` with the expected text taken from the "old" column filled positionally.

Beads sample arguments for the beads table: ids `a b`; parent `p`, path `q`; cause `c`, applied `1`, total `3`, pending `2`; error `e`; message `m`; key `k`; option `o`; name `n`; source `s`.

## sc-composer (crates/sc-composer/src/messages.rs; bead w2_5; 120 rows)

| const | old | new |
|---|---|---|
| EXPECTED_RENDER_CONTEXTS | `` expected {0} render contexts for {1} passes, got {2} `` | `` expected {parsed} render contexts for {parsed2} passes, got {contexts} `` |
| RENDER_CONTEXT_PASS | `` render context pass {0} does not match header pass {1} `` | `` render context pass {context_pass_number} does not match header pass {header_pass_number} `` |
| FAILED_TO_CANONICALIZE | `` failed to canonicalize workspace root: {0} `` | `` failed to canonicalize workspace root: {root} `` |
| FAILED_TO_CREATE | `` failed to create prompts dir: {0} `` | `` failed to create prompts dir: {prompts_dir} `` |
| FAILED_TO_UPDATE | `` failed to update gitignore: {0} `` | `` failed to update gitignore: {gitignore} `` |
| FAILED_TO_READ | `` failed to read text file: {0} `` | `` failed to read text file: {path} `` |
| FAILED_TO_SCAN | `` failed to scan templates in {0} `` | `` failed to scan templates in {error} `` |
| WRITE_TEMPLATE_LINT | `` write template lint {0} report: {1} `` | `` write template lint {kind} report: {path} `` |
| DOCTYPE_HTML_HTML | `` <!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint {0}</title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd>{1}</dd><dt>Status</dt><dd class=\"{2}\">{3}</dd><dt>Findings</dt><dd>{4}</dd><dt>Raw payload</dt><dd><a href=\"{5}\">{6}</a></dd></dl><h2>Diagnostics</h2><pre>{7}</pre><h2>Findings</h2><pre>{8}</pre><details><summary>Full JSON envelope</summary><pre>{9}</pre></details></body></html> `` | `` <!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint {escape}</title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd>{escape2}</dd><dt>Status</dt><dd class=\"{escape3}\">{escape4}</dd><dt>Findings</dt><dd>{count}</dd><dt>Raw payload</dt><dd><a href=\"{escape5}\">{escape6}</a></dd></dl><h2>Diagnostics</h2><pre>{escape7}</pre><h2>Findings</h2><pre>{escape8}</pre><details><summary>Full JSON envelope</summary><pre>{escape9}</pre></details></body></html> `` |
| ALL_REQUIRES_EXACTLY | `` --all requires exactly {0} --pass N groups for this template, got {1} `` | `` --all requires exactly {count} --pass N groups for this template, got {request} `` |
| FAILED_TO_READ_2 | `` failed to read template metadata {0} `` | `` failed to read template metadata {template} `` |
| AFTER_RENDER_PASS | `` {0} (after render pass {1}) `` | `` {diagnostic} (after render pass {pass_number}) `` |
| RENDERED_JSON_EXCEEDS | `` rendered JSON exceeds the maximum nesting depth of {0} at line {1}, column {2}, byte offset {3} `` | `` rendered JSON exceeds the maximum nesting depth of {MAX_JSON_NESTING_DEPTH} at line {line}, column {column}, byte offset {byte_offset} `` |
| RENDERED_JSON_IS | `` rendered JSON is invalid at line {0}, column {1}, byte offset {2} `` | `` rendered JSON is invalid at line {line}, column {column}, byte offset {byte_offset} `` |
| EXPLICIT_CALLER_VALUES | `` {0} explicit caller values{1}; {2} environment values{3}; {4} template-pack defaults{5}; {6} root frontmatter defaults{7}; {8} included frontmatter defaults{9} `` | `` {explicit} explicit caller values{format_context_names}; {environment} environment values{format_context_names2}; {template_pack_defaults} template-pack defaults{format_context_names3}; {root_defaults} root frontmatter defaults{format_context_names4}; {included_defaults} included frontmatter defaults{format_context_names5} `` |
| UNDEFINED_VARIABLE | `` undefined variable: {0}{1} `` | `` undefined variable: {expression}{location} `` |
| UNDEFINED_VALUE | `` undefined value{0} `` | `` undefined value{location} `` |
| FAILED_TO_CANONICALIZE_2 | `` failed to canonicalize root: {0} `` | `` failed to canonicalize root: {root_path} `` |
| TEMPLATE_PATH_ESCAPES | `` template path escapes configured roots: {0} `` | `` template path escapes configured roots: {candidate} `` |
| FAILED_TO_EDIT | `` failed to edit template: {0} `` | `` failed to edit template: {path} `` |
| INVALID_TEMPLATE_INIT | `` invalid template-init variable `{0}`: {1} `` | `` invalid template-init variable `{name}`: {error} `` |
| VALUES_NOT_FOUND | `` values not found in file: {0}. Check for typos or differences in whitespace/encoding. `` | `` values not found in file: {missing}. Check for typos or differences in whitespace/encoding. `` |
| VALUES_COULD_NOT | `` values could not be substituted without overlap: {0}. Check for typos, duplicate literal assignments, or overlapping replacements. `` | `` values could not be substituted without overlap: {unavailable}. Check for typos, duplicate literal assignments, or overlapping replacements. `` |
| QUOTED_JSON_PLACEHOLDER | `` quoted JSON placeholder `{0}` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md `` | `` quoted JSON placeholder `{expression}` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md `` |
| QUOTED_JSON_PLACEHOLDER_2 | `` quoted JSON placeholder `{0}` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field `` | `` quoted JSON placeholder `{expression}` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field `` |
| ENVIRONMENT_VARIABLE | `` environment variable `{0}` `` | `` environment variable `{name}` `` |
| IS_NOT_VALID | `` {0} is not valid Unicode: `{1}` `` | `` {label} is not valid Unicode: `{invalid}` `` |
| INVALID_ENVIRONMENT_DERIVED | `` invalid environment-derived variable `{0}`: {1} `` | `` invalid environment-derived variable `{suffix}`: {error} `` |
| INVALID_VAR_NAME | `` invalid `--var` name `{0}`: {1} `` | `` invalid `--var` name `{key}`: {error} `` |
| DEPLOYED_FILE_NOT | `` deployed file not found: {0} `` | `` deployed file not found: {deployed_path} `` |
| DEPLOYED_FILE_IS | `` deployed file is not valid UTF-8 text: {0} `` | `` deployed file is not valid UTF-8 text: {deployed_path} `` |
| FAILED_TO_READ_3 | `` failed to read deployed file: {0} `` | `` failed to read deployed file: {deployed_path} `` |
| INVALID_BUILTIN_OVERRIDE | `` invalid builtin override `{0}` `` | `` invalid builtin override `{name}` `` |
| USE_ONE_OF | `` use one of {0} `` | `` use one of {BUILTIN_VARIABLE_NAMES} `` |
| FAILED_TO_WRITE | `` failed to write {0} `` | `` failed to write {output} `` |
| FAILED_TO_OPEN | `` failed to open {0} `` | `` failed to open {output} `` |
| FAILED_TO_INSPECT | `` failed to inspect append target {0} `` | `` failed to inspect append target {output} `` |
| FAILED_TO_PARSE | `` failed to parse checked JSON from template {0} `` | `` failed to parse checked JSON from template {template_path} `` |
| FAILED_TO_APPEND | `` failed to append JSON record; rollback also failed ({0}); a partial last line may remain; inspect and restore the append target {1} `` | `` failed to append JSON record; rollback also failed ({rollback_error}); a partial last line may remain; inspect and restore the append target {escape_human_text} `` |
| FAILED_TO_READ_4 | `` failed to read {0} `` | `` failed to read {output} `` |
| INCLUDE_DEPTH_EXCEEDED | `` include depth exceeded maximum of {0} `` | `` include depth exceeded maximum of {max_depth} `` |
| INCLUDE_CYCLE_DETECTED | `` include cycle detected at {0} `` | `` include cycle detected at {path} `` |
| FAILED_TO_HASH | `` failed to hash template {0}: {1} `` | `` failed to hash template {path}: {error} `` |
| TEMPLATE_FILE_IS | `` template file is not valid UTF-8: {0} `` | `` template file is not valid UTF-8: {path} `` |
| RESOLVED_INCLUDE_MANIFEST | `` resolved include manifest is invalid: {0} `` | `` resolved include manifest is invalid: {error} `` |
| CANNOT_DERIVE_A | `` cannot derive a canonical source for {0} `` | `` cannot derive a canonical source for {path} `` |
| ALLOWED_ROOT | `` allowed-root-{0} `` | `` allowed-root-{index} `` |
| INCLUDE_PATH_IS | `` include path is outside the configured source roots: {0} `` | `` include path is outside the configured source roots: {path} `` |
| INVALID_CANONICAL_INCLUDE | `` invalid canonical include source: {0} `` | `` invalid canonical include source: {error} `` |
| INCLUDE_PATH_ESCAPES | `` include path escapes confinement root: {0} `` | `` include path escapes confinement root: {escape} `` |
| FAILED_TO_READ_5 | `` failed to read var-file {0} `` | `` failed to read var-file {path} `` |
| JSON_INTEGER_IS | `` JSON integer {0} is outside the representable range `` | `` JSON integer {value} is outside the representable range `` |
| UNSUPPORTED_YAML_MERGE | `` unsupported YAML merge key `<<` at line {0}, column {1}; expand the mapping explicitly to preserve inherited fields `` | `` unsupported YAML merge key `<<` at line {line}, column {column}; expand the mapping explicitly to preserve inherited fields `` |
| INVALID_VAR_FILE | `` invalid var-file key `{0}`: {1} `` | `` invalid var-file key `{key}`: {error} `` |
| INVALID_VAR_FILE_2 | `` invalid var-file value for `{0}`: {1} `` | `` invalid var-file value for `{key}`: {error} `` |
| DUPLICATE_ENTRY_WITH | `` duplicate entry with key {0} `` | `` duplicate entry with key {key} `` |
| INVALID_FRONTMATTER_VARIABLE | `` invalid frontmatter variable name: {0} `` | `` invalid frontmatter variable name: {error} `` |
| INVALID_FRONTMATTER_VARIABLE_2 | `` invalid frontmatter {0} variable name: {1} `` | `` invalid frontmatter {section_name} variable name: {error} `` |
| DUPLICATE_EXPLICIT_PASS | `` duplicate explicit pass number in stacked frontmatter: {0} `` | `` duplicate explicit pass number in stacked frontmatter: {frontmatter} `` |
| FAILED_TO_PARSE_2 | `` failed to parse YAML frontmatter block starting at line {0}: {1} `` | `` failed to parse YAML frontmatter block starting at line {block_line}: {error} `` |
| UNKNOWN_FRONTMATTER_KEY | `` unknown frontmatter key `{0}` is ignored; put custom data under `metadata` `` | `` unknown frontmatter key `{key}` is ignored; put custom data under `metadata` `` |
| PATH_IS_MISSING | `` {0} path {1} is missing {2} key {3} `` | `` {name} path {path} is missing {missing_key_kind} key {key} `` |
| INPUT_IS_BYTES | `` {0} {1} input is {2} bytes; maximum is {3} bytes `` | `` {format} {label} input is {source} bytes; maximum is {maximum_bytes} bytes `` |
| JSON_TEMPLATE_IS | `` JSON template is not a supported known document: {0} `` | `` JSON template is not a supported known document: {message} `` |
| JSON_PARSER_REJECTED | `` JSON parser rejected rendered input: {0} `` | `` JSON parser rejected rendered input: {message} `` |
| JSON_TEMPLATE_CONTAINS | `` JSON template contains trailing input: {0} `` | `` JSON template contains trailing input: {error} `` |
| JSON_RENDERED_INPUT | `` JSON rendered input contains trailing input: {0} `` | `` JSON rendered input contains trailing input: {error} `` |
| JSON_NESTING_DEPTH | `` JSON nesting depth exceeds the maximum of {0} `` | `` JSON nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH} `` |
| DUPLICATE_INCLUDE_VARIABLE | `` duplicate include variable: {0} `` | `` duplicate include variable: {variable} `` |
| DUPLICATE_EXCLUDE_VARIABLE | `` duplicate exclude variable: {0} `` | `` duplicate exclude variable: {variable} `` |
| VARIABLE_APPEARS_IN | `` variable appears in both include and exclude filters: {0} `` | `` variable appears in both include and exclude filters: {variable} `` |
| VARIABLE_HAS_MULTIPLE | `` variable has multiple structural occurrences: {0} `` | `` variable has multiple structural occurrences: {occurrence} `` |
| TEMPLATE_FRONTMATTER_IS | `` {0} template frontmatter is invalid: {1} `` | `` {label} template frontmatter is invalid: {error} `` |
| RAW_TEXT_TEMPLATE | `` raw-text template frontmatter is invalid: {0} `` | `` raw-text template frontmatter is invalid: {error} `` |
| CANDIDATE_BYTES | `` {0} (candidate bytes {1}..{2}) `` | `` {message} (candidate bytes {span}..{span2}) `` |
| EXTRACTION_DOES_NOT | `` {0} extraction does not support Jinja statements or comments `` | `` {label} extraction does not support Jinja statements or comments `` |
| STRING_CHANGED_TYPE | `` {0} string {1} changed type `` | `` {format} string {kind} changed type `` |
| VALUE_DOES_NOT | `` {0} value does not match the known template `` | `` {format} value does not match the known template `` |
| KEYS_DO_NOT | `` {0} {1} keys do not match the known template `` | `` {format} {format2} keys do not match the known template `` |
| LENGTH_DOES_NOT | `` {0} {1} length does not match the known template `` | `` {format} {kind} length does not match the known template `` |
| EXTRACTION_EXCEEDED_THE | `` {0} extraction exceeded the maximum of {1} occurrences `` | `` {format} extraction exceeded the maximum of {maximum} occurrences `` |
| PLACEHOLDERS_IN_KEYS | `` {0}; placeholders in keys are unsupported `` | `` {description}; placeholders in keys are unsupported `` |
| TOML_NESTING_DEPTH | `` TOML nesting depth exceeds the maximum of {0} `` | `` TOML nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH} `` |
| TOML_TEMPLATE_IS | `` TOML template is not a supported known document: {0} `` | `` TOML template is not a supported known document: {message} `` |
| TOML_PARSER_REJECTED | `` TOML parser rejected rendered input: {0} `` | `` TOML parser rejected rendered input: {message} `` |
| TEMPLATE_FRONTMATTER_IS_2 | `` template frontmatter is not supported: {0} `` | `` template frontmatter is not supported: {error} `` |
| STRIPPED_RENDERED_XML | `` stripped rendered XML preamble bytes 0..{0} (line {1}, column {2}) `` | `` stripped rendered XML preamble bytes 0..{prefix} (line {prefix2}, column {prefix3}) `` |
| VARIABLE_OCCURRENCE_WAS | `` variable occurrence was not observed in rendered XML: {0} `` | `` variable occurrence was not observed in rendered XML: {variable} `` |
| RENDERED_XML_ELEMENT | `` rendered XML element does not match template structure: expected {0}, found {1} `` | `` rendered XML element does not match template structure: expected {template}, found {rendered} `` |
| RENDERED_XML_ATTRIBUTES | `` rendered XML attributes do not match template element {0} `` | `` rendered XML attributes do not match template element {template} `` |
| RENDERED_XML_CHILD | `` rendered XML child structure does not match template element {0} `` | `` rendered XML child structure does not match template element {template} `` |
| RENDERED_XML_NODE | `` rendered XML node structure does not match template element {0} `` | `` rendered XML node structure does not match template element {template} `` |
| XML_EXTRACTION_EXCEEDED | `` XML extraction exceeded the maximum of {0} occurrences `` | `` XML extraction exceeded the maximum of {MAX_XML_OCCURRENCES} occurrences `` |
| XML_PARSER_REJECTED | `` XML parser rejected input: {0} `` | `` XML parser rejected input: {error} `` |
| INVALID_XML_ENTITY | `` invalid XML entity: {0} `` | `` invalid XML entity: {error} `` |
| INVALID_XML_TEXT | `` invalid XML text: {0} `` | `` invalid XML text: {error} `` |
| INVALID_XML_TEXT_2 | `` invalid XML text entity: {0} `` | `` invalid XML text entity: {error} `` |
| INVALID_XML_CDATA | `` invalid XML CDATA: {0} `` | `` invalid XML CDATA: {error} `` |
| XML_NAME_IS | `` XML name is not valid UTF-8: {0} `` | `` XML name is not valid UTF-8: {error} `` |
| INVALID_XML_ATTRIBUTE | `` invalid XML attribute: {0} `` | `` invalid XML attribute: {error} `` |
| INVALID_XML_ATTRIBUTE_2 | `` invalid XML attribute value: {0} `` | `` invalid XML attribute value: {error} `` |
| XML_NESTING_DEPTH | `` XML nesting depth exceeds the maximum of {0} `` | `` XML nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH} `` |
| YAML_NESTING_DEPTH | `` YAML nesting depth exceeds the maximum of {0} `` | `` YAML nesting depth exceeds the maximum of {MAXIMUM_NESTING_DEPTH} `` |
| DUPLICATE_YAML_MAPPING | `` duplicate YAML mapping key: {0} `` | `` duplicate YAML mapping key: {key} `` |
| YAML_TEMPLATE_IS | `` YAML template is not a supported known document: {0} `` | `` YAML template is not a supported known document: {message} `` |
| YAML_PARSER_REJECTED | `` YAML parser rejected rendered input: {0} `` | `` YAML parser rejected rendered input: {message} `` |
| OF_THE_PASS | `` {0}:{1} of the pass {2} input `` | `` {located}:{located2} of the pass {pass} input `` |
| DUPLICATE_FRONTMATTER_VARIABLE | `` duplicate frontmatter variable declaration: {0} `` | `` duplicate frontmatter variable declaration: {variable} `` |
| UNDECLARED_REFERENCED_TOKEN | `` undeclared referenced token: {0} `` | `` undeclared referenced token: {variable} `` |
| LEGACY_JSON_ESCAPE | `` legacy JSON escape mode requires a string value for quoted placeholder `{0}` `` | `` legacy JSON escape mode requires a string value for quoted placeholder `{name}` `` |
| INCLUDED_TEMPLATE_JSON | `` included template JSON escape mode conflicts with root: root `{0}` uses effective mode `{1}`, but included template `{2}` declares `{3}`; included templates must match the root mode `` | `` included template JSON escape mode conflicts with root: root `{resolved_path}` uses effective mode `{serde_json}`, but included template `{path}` declares `{serde_json2}`; included templates must match the root mode `` |
| UNBOUND_VARIABLE | `` unbound variable: {0} `` | `` unbound variable: {variable} `` |
| EXTRA_PROVIDED_VARIABLE | `` extra provided variable: {0} `` | `` extra provided variable: {variable} `` |
| ROOT_TEMPLATE_HAS | `` root template has no frontmatter; run `sc-compose frontmatter-init {0}` `` | `` root template has no frontmatter; run `sc-compose frontmatter-init {resolved_path}` `` |
| INCLUDED_FILE_HAS | `` included file has no frontmatter; run `sc-compose frontmatter-init {0}` `` | `` included file has no frontmatter; run `sc-compose frontmatter-init {path}` `` |
| VARIABLE_NOT_PROVIDED | `` variable {0} not provided, using default: {1} `` | `` variable {variable} not provided, using default: {value_json} `` |
| MISSING_REQUIRED_VARIABLE | `` missing required variable: {0} `` | `` missing required variable: {variable} `` |
| MISSING_REQUIRED_NESTED | `` missing required nested field: {0} `` | `` missing required nested field: {missing_path} `` |
| REQUIRED_NESTED_FIELD | `` required nested field path {0} expected an object at {1} `` | `` required nested field path {variable} expected an object at {at_path} `` |
| DUPLICATE_KEY_IN_EXTRACTED_INPUT | `` duplicate key in extracted input: {0} `` | `` duplicate key in extracted input: {key} `` |

## sc-composer-beads (crates/sc-composer-beads/src/error/messages.rs; bead w2_8a; 13 rows)

| const | old | new |
|---|---|---|
| RECONCILE_IDS | `` reconcile with bd show {0} before pouring again `` | `` reconcile with bd show {ids} before pouring again `` |
| OUTPUT_PARENT_MISSING | `` parent directory `{0}` for `{1}` must exist `` | `` parent directory `{parent}` for `{path}` must exist `` |
| OUTPUT_PARENT_NOT_DIRECTORY | `` parent `{0}` must be a directory `` | `` parent `{parent}` must be a directory `` |
| APPLY_PARTIAL_WRITES | `` {0}; applied {1} of {2} writes, {3} pending; rerun the same command to finish `` | `` {cause}; applied {applied} of {total} writes, {pending} pending; rerun the same command to finish `` |
| READBACK_FAILED | `` read-back failed after writes: {0} `` | `` read-back failed after writes: {cause} `` |
| INSPECT_DESTINATION | `` cannot inspect output destination: {0} `` | `` cannot inspect output destination: {error} `` |
| PUBLISH_OUTPUT | `` cannot publish output: {0} `` | `` cannot publish output: {message} `` |
| DUPLICATE_FIELD | `` duplicate field `{0}` `` | `` duplicate field `{key}` `` |
| UNKNOWN_OPTION | `` unknown option `{0}` `` | `` unknown option `{option}` `` |
| VARIABLE_MISSING | `` missing variable `{0}` `` | `` missing variable `{name}` `` |
| VARIABLE_NOT_LIST | `` variable `{0}` must be a list of strings `` | `` variable `{name}` must be a list of strings `` |
| PLACEHOLDER_INVALID | `` invalid placeholder in `{0}` `` | `` invalid placeholder in `{source}` `` |
| VARIABLE_NOT_SCALAR | `` variable `{0}` must be a string, number, or boolean `` | `` variable `{name}` must be a string, number, or boolean `` |

## sc-compose-reports (crates/sc-compose-reports/src/messages.rs; bead w2_9; 19 rows)

| const | old | new |
|---|---|---|
| MUST_DEFINE_ONE | `` {0} must define one or more [[report]] entries `` | `` {REPORT_CATALOG_RELATIVE_PATH} must define one or more [[report]] entries `` |
| REPORT_USES_UNSUPPORTED | `` report '{0}' uses unsupported kind '{1}' `` | `` report '{report}' uses unsupported kind '{report2}' `` |
| REPORT_FIELD_MUST | `` report '{0}' field '{1}' must be a normalized relative path `` | `` report '{report}' field '{field}' must be a normalized relative path `` |
| DUPLICATE_REPORT_ID | `` duplicate report id '{0}' in {1} `` | `` duplicate report id '{report}' in {REPORT_CATALOG_RELATIVE_PATH} `` |
| REPORT_ID_DOES | `` report id '{0}' does not match catalog id '{1}' `` | `` report id '{metadata}' does not match catalog id '{report}' `` |
| SMOKE_FIXTURE_MUST | `` smoke fixture {0} must remain under workspace root {1} `` | `` smoke fixture {fixture_path} must remain under workspace root {workspace_root} `` |
| FAILED_TO_CANONICALIZE | `` failed to canonicalize workspace root {0} `` | `` failed to canonicalize workspace root {workspace_root} `` |
| STATE_AS | ``   state \"{0}\" as {1} `` | ``   state \"{escape_label}\" as {sanitize_node_id} `` |
| FAILED_TO_RESOLVE | `` failed to resolve {0} `` | `` failed to resolve {joined} `` |
| FAILED_TO_CREATE | `` failed to create {0} `` | `` failed to create {path} `` |
| FAILED_TO_RENDER | `` failed to render Mermaid from {0} `` | `` failed to render Mermaid from {absolute_spec_path} `` |
| FAILED_TO_READ | `` failed to read semantic spec {0} `` | `` failed to read semantic spec {absolute_spec_path} `` |
| FAILED_TO_PARSE | `` failed to parse semantic spec {0} `` | `` failed to parse semantic spec {absolute_spec_path} `` |
| REPORTING_TEMPLATES_MUST | `` reporting.templates.{0} must not define both 'source' and 'path' `` | `` reporting.templates.{family} must not define both 'source' and 'path' `` |
| REPORTING_TEMPLATES_MUST_2 | `` reporting.templates.{0} must define either 'source' or 'path' `` | `` reporting.templates.{family} must define either 'source' or 'path' `` |
| REPO_TEMPLATE | `` repo-template/{0} `` | `` repo-template/{to_forward_slash} `` |
| TEMPLATE_MUST_END | `` template '{0}' must end with .j2 `` | `` template '{file_name}' must end with .j2 `` |
| ENTRYPOINT_MUST_REMAIN | `` entrypoint must remain under {0} `` | `` entrypoint must remain under {report_root} `` |
| ARTIFACT_MUST_REMAIN_2 | `` artifact must remain under {0} `` | `` artifact must remain under {latest_report_root} `` |

## sc-compose-packs (crates/sc-compose-packs/src/messages.rs; bead w2_10; 14 rows)

| const | old | new |
|---|---|---|
| FAILED_TO_READ | `` failed to read example {0} `` | `` failed to read example {meta} `` |
| SAMPLE_VARS_JSON | `` {0}.sample-vars.json `` | `` {meta}.sample-vars.json `` |
| FAILED_TO_CREATE | `` failed to create user template root {0} `` | `` failed to create user template root {source_dir} `` |
| FAILED_TO_WRITE | `` failed to write {0} `` | `` failed to write {readme} `` |
| FAILED_TO_INSPECT | `` failed to inspect {0} `` | `` failed to inspect {source} `` |
| FAILED_TO_RESOLVE | `` failed to resolve template source {0} `` | `` failed to resolve template source {source} `` |
| FAILED_TO_RESOLVE_2 | `` failed to resolve {0} `` | `` failed to resolve {source_dir} `` |
| FAILED_TO_READ_2 | `` failed to read {0} `` | `` failed to read {path} `` |
| FAILED_TO_ENUMERATE | `` failed to enumerate {0} `` | `` failed to enumerate {path} `` |
| EXAMPLE_PACK_NAME | `` example pack name `{0}` is ambiguous between {1} `` | `` example pack name `{name}` is ambiguous between {paths} `` |
| FAILED_TO_PARSE | `` failed to parse {0} `` | `` failed to parse {manifest_path} `` |
| INVALID_TEMPLATE_JSON | `` invalid template.json input_defaults key `{0}`: {1} `` | `` invalid template.json input_defaults key `{key}`: {error} `` |
| FAILED_TO_CREATE_2 | `` failed to create {0} `` | `` failed to create {destination} `` |
| FAILED_TO_COPY | `` failed to copy {0} into {1} `` | `` failed to copy {source} into {context} `` |

## sc-compose (crates/sc-compose/src/messages.rs; bead w2_13; 14 rows)

| const | old | new |
|---|---|---|
| FAILED_TO_DETERMINE | `` failed to determine {0} `` | `` failed to determine {name} `` |
| FAILED_TO_CANONICALIZE | `` failed to canonicalize root {0} `` | `` failed to canonicalize root {root} `` |
| INVALID_PASS_NUMBER | `` invalid pass number `{0}`: {1} `` | `` invalid pass number `{value}`: {error} `` |
| FAILED_TO_INITIALIZE | `` failed to initialize observability logger for log root {0} `` | `` failed to initialize observability logger for log root {log_root} `` |
| ACTIVE_LOG_PATH | `` active_log_path: {0} `` | `` active_log_path: {path} `` |
| DROPPED_EVENTS_TOTAL | `` dropped_events_total: {0} `` | `` dropped_events_total: {count} `` |
| FLUSH_ERRORS_TOTAL | `` flush_errors_total: {0} `` | `` flush_errors_total: {count} `` |
| QUERY_STATE | `` query_state: {0} `` | `` query_state: {state} `` |
| MAINTENANCE_STATE | `` maintenance_state: {0} `` | `` maintenance_state: {state} `` |
| LAST_ERROR | `` last_error: {0} `` | `` last_error: {message} `` |
| EPHEMERAL_REMOVED_WHEN | `` {0} (ephemeral: removed when this command exited) `` | `` {text} (ephemeral: removed when this command exited) `` |
| FAILED_TO_READ | `` failed to read {0} file {1} `` | `` failed to read {label} file {path} `` |
| USE_A_VALID | `` use a valid {0} variable name `` | `` use a valid {filter_name} variable name `` |
| FAILED_TO_CANONICALIZE_2 | `` failed to canonicalize workspace root {0} `` | `` failed to canonicalize workspace root {root} `` |
