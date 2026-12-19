//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use crate::messages as m;

    enum Template {
        Text(&'static str),
        Builder(fn(&[&str]) -> String),
    }

    fn json_malformed(args: &[&str]) -> String {
        crate::render_check::malformed_json_message(args[0], args[1], args[2])
    }

    fn unbound(args: &[&str]) -> String {
        crate::validation::unbound_variable_message(args[0])
    }

    fn root_frontmatter(args: &[&str]) -> String {
        crate::validation::missing_frontmatter_message("root template", args[0])
    }

    fn included_frontmatter(args: &[&str]) -> String {
        crate::validation::missing_frontmatter_message("included file", args[0])
    }

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(Template, &[&str], &str)] = &[
        (Template::Text(crate::codes::ERR_INCLUDE_DEPTH.message()), &["<max_depth>"], "include depth exceeded maximum of <max_depth>"),
        (Template::Text(crate::codes::ERR_INCLUDE_CYCLE.message()), &["<path>"], "include cycle detected at <path>"),
        (Template::Text(m::DUPLICATE_KEY_IN_EXTRACTED_INPUT), &["<key>"], "duplicate key in extracted input: <key>"),
        (Template::Text(m::EXPECTED_RENDER_CONTEXTS), &["<parsed>", "<parsed2>", "<contexts>"], "expected <parsed> render contexts for <parsed2> passes, got <contexts>"),
        (Template::Text(m::RENDER_CONTEXT_PASS), &["<context_pass_number>", "<header_pass_number>"], "render context pass <context_pass_number> does not match header pass <header_pass_number>"),
        (Template::Text(m::FAILED_TO_CANONICALIZE), &["<root>"], "failed to canonicalize workspace root: <root>"),
        (Template::Text(m::FAILED_TO_CREATE), &["<prompts_dir>"], "failed to create prompts dir: <prompts_dir>"),
        (Template::Text(m::FAILED_TO_UPDATE), &["<gitignore>"], "failed to update gitignore: <gitignore>"),
        (Template::Text(m::FAILED_TO_READ), &["<path>"], "failed to read text file: <path>"),
        (Template::Text(m::FAILED_TO_SCAN), &["<error>"], "failed to scan templates in <error>"),
        (Template::Text(m::WRITE_TEMPLATE_LINT), &["<kind>", "<path>"], "write template lint <kind> report: <path>"),
        (Template::Text(m::DOCTYPE_HTML_HTML), &["<escape>", "<escape2>", "<escape3>", "<escape4>", "<count>", "<escape5>", "<escape6>", "<escape7>", "<escape8>", "<escape9>"], "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint <escape></title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd><escape2></dd><dt>Status</dt><dd class=\"<escape3>\"><escape4></dd><dt>Findings</dt><dd><count></dd><dt>Raw payload</dt><dd><a href=\"<escape5>\"><escape6></a></dd></dl><h2>Diagnostics</h2><pre><escape7></pre><h2>Findings</h2><pre><escape8></pre><details><summary>Full JSON envelope</summary><pre><escape9></pre></details></body></html>"),
        (Template::Text(m::ALL_REQUIRES_EXACTLY), &["<count>", "<request>"], "--all requires exactly <count> --pass N groups for this template, got <request>"),
        (Template::Text(m::FAILED_TO_READ_2), &["<template>"], "failed to read template metadata <template>"),
        (Template::Text(m::AFTER_RENDER_PASS), &["<diagnostic>", "<pass_number>"], "<diagnostic> (after render pass <pass_number>)"),
        (Template::Text(crate::codes::ERR_RENDER_JSON_DEPTH_LIMIT.message()), &["<MAX_JSON_NESTING_DEPTH>", "<line>", "<column>", "<byte_offset>"], "rendered JSON exceeds the maximum nesting depth of <MAX_JSON_NESTING_DEPTH> at line <line>, column <column>, byte offset <byte_offset>"),
        (Template::Builder(json_malformed), &["<line>", "<column>", "<byte_offset>"], "rendered JSON is invalid at line <line>, column <column>, byte offset <byte_offset>"),
        (Template::Text(m::EXPLICIT_CALLER_VALUES), &["<explicit>", "<format_context_names>", "<environment>", "<format_context_names2>", "<template_pack_defaults>", "<format_context_names3>", "<root_defaults>", "<format_context_names4>", "<included_defaults>", "<format_context_names5>"], "<explicit> explicit caller values<format_context_names>; <environment> environment values<format_context_names2>; <template_pack_defaults> template-pack defaults<format_context_names3>; <root_defaults> root frontmatter defaults<format_context_names4>; <included_defaults> included frontmatter defaults<format_context_names5>"),
        (Template::Text(m::UNDEFINED_VARIABLE), &["<expression>", "<location>"], "undefined variable: <expression><location>"),
        (Template::Text(m::UNDEFINED_VALUE), &["<location>"], "undefined value<location>"),
        (Template::Text(m::FAILED_TO_CANONICALIZE_2), &["<root_path>"], "failed to canonicalize root: <root_path>"),
        (Template::Text(crate::codes::ERR_RESOLVE_ESCAPE.message()), &["<candidate>"], "template path escapes configured roots: <candidate>"),
        (Template::Text(m::FAILED_TO_EDIT), &["<path>"], "failed to edit template: <path>"),
        (Template::Text(m::INVALID_TEMPLATE_INIT), &["<name>", "<error>"], "invalid template-init variable `<name>`: <error>"),
        (Template::Text(m::VALUES_NOT_FOUND), &["<missing>"], "values not found in file: <missing>. Check for typos or differences in whitespace/encoding."),
        (Template::Text(m::VALUES_COULD_NOT), &["<unavailable>"], "values could not be substituted without overlap: <unavailable>. Check for typos, duplicate literal assignments, or overlapping replacements."),
        (Template::Text(crate::codes::ERR_JSON_MODE_CONTRACT.message()), &["<expression>"], "quoted JSON placeholder `<expression>` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md"),
        (Template::Text(crate::codes::WARN_JSON_QUOTED_PLACEHOLDER.message()), &["<expression>"], "quoted JSON placeholder `<expression>` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field"),
        (Template::Text(m::ENVIRONMENT_VARIABLE), &["<name>"], "environment variable `<name>`"),
        (Template::Text(m::IS_NOT_VALID), &["<label>", "<invalid>"], "<label> is not valid Unicode: `<invalid>`"),
        (Template::Text(m::INVALID_ENVIRONMENT_DERIVED), &["<suffix>", "<error>"], "invalid environment-derived variable `<suffix>`: <error>"),
        (Template::Text(m::INVALID_VAR_NAME), &["<key>", "<error>"], "invalid `--var` name `<key>`: <error>"),
        (Template::Text(m::DEPLOYED_FILE_NOT), &["<deployed_path>"], "deployed file not found: <deployed_path>"),
        (Template::Text(m::DEPLOYED_FILE_IS), &["<deployed_path>"], "deployed file is not valid UTF-8 text: <deployed_path>"),
        (Template::Text(m::FAILED_TO_READ_3), &["<deployed_path>"], "failed to read deployed file: <deployed_path>"),
        (Template::Text(m::INVALID_BUILTIN_OVERRIDE), &["<name>"], "invalid builtin override `<name>`"),
        (Template::Text(m::USE_ONE_OF), &["<BUILTIN_VARIABLE_NAMES>"], "use one of <BUILTIN_VARIABLE_NAMES>"),
        (Template::Text(m::FAILED_TO_WRITE), &["<output>"], "failed to write <output>"),
        (Template::Text(m::FAILED_TO_OPEN), &["<output>"], "failed to open <output>"),
        (Template::Text(m::FAILED_TO_INSPECT), &["<output>"], "failed to inspect append target <output>"),
        (Template::Text(m::FAILED_TO_PARSE), &["<template_path>"], "failed to parse checked JSON from template <template_path>"),
        (Template::Text(m::FAILED_TO_APPEND), &["<rollback_error>", "<escape_human_text>"], "failed to append JSON record; rollback also failed (<rollback_error>); a partial last line may remain; inspect and restore the append target <escape_human_text>"),
        (Template::Text(m::FAILED_TO_READ_4), &["<output>"], "failed to read <output>"),
        (Template::Text(m::FAILED_TO_HASH), &["<path>", "<error>"], "failed to hash template <path>: <error>"),
        (Template::Text(m::TEMPLATE_FILE_IS), &["<path>"], "template file is not valid UTF-8: <path>"),
        (Template::Text(m::RESOLVED_INCLUDE_MANIFEST), &["<error>"], "resolved include manifest is invalid: <error>"),
        (Template::Text(m::CANNOT_DERIVE_A), &["<path>"], "cannot derive a canonical source for <path>"),
        (Template::Text(m::ALLOWED_ROOT), &["<index>"], "allowed-root-<index>"),
        (Template::Text(m::INCLUDE_PATH_IS), &["<path>"], "include path is outside the configured source roots: <path>"),
        (Template::Text(m::INVALID_CANONICAL_INCLUDE), &["<error>"], "invalid canonical include source: <error>"),
        (Template::Text(m::INCLUDE_PATH_ESCAPES), &["<escape>"], "include path escapes confinement root: <escape>"),
        (Template::Text(m::FAILED_TO_READ_5), &["<path>"], "failed to read var-file <path>"),
        (Template::Text(m::JSON_INTEGER_IS), &["<value>"], "JSON integer <value> is outside the representable range"),
        (Template::Text(m::UNSUPPORTED_YAML_MERGE), &["<line>", "<column>"], "unsupported YAML merge key `<<` at line <line>, column <column>; expand the mapping explicitly to preserve inherited fields"),
        (Template::Text(m::INVALID_VAR_FILE), &["<key>", "<error>"], "invalid var-file key `<key>`: <error>"),
        (Template::Text(m::INVALID_VAR_FILE_2), &["<key>", "<error>"], "invalid var-file value for `<key>`: <error>"),
        (Template::Text(m::DUPLICATE_ENTRY_WITH), &["<key>"], "duplicate entry with key <key>"),
        (Template::Text(m::INVALID_FRONTMATTER_VARIABLE), &["<error>"], "invalid frontmatter variable name: <error>"),
        (Template::Text(m::INVALID_FRONTMATTER_VARIABLE_2), &["<section_name>", "<error>"], "invalid frontmatter <section_name> variable name: <error>"),
        (Template::Text(m::DUPLICATE_EXPLICIT_PASS), &["<frontmatter>"], "duplicate explicit pass number in stacked frontmatter: <frontmatter>"),
        (Template::Text(m::FAILED_TO_PARSE_2), &["<block_line>", "<error>"], "failed to parse YAML frontmatter block starting at line <block_line>: <error>"),
        (Template::Text(crate::codes::WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY.message()), &["<key>"], "unknown frontmatter key `<key>` is ignored; put custom data under `metadata`"),
        (Template::Text(m::PATH_IS_MISSING), &["<name>", "<path>", "<missing_key_kind>", "<key>"], "<name> path <path> is missing <missing_key_kind> key <key>"),
        (Template::Text(m::INPUT_IS_BYTES), &["<format>", "<label>", "<source>", "<maximum_bytes>"], "<format> <label> input is <source> bytes; maximum is <maximum_bytes> bytes"),
        (Template::Text(m::JSON_TEMPLATE_IS), &["<message>"], "JSON template is not a supported known document: <message>"),
        (Template::Text(m::JSON_PARSER_REJECTED), &["<message>"], "JSON parser rejected rendered input: <message>"),
        (Template::Text(m::JSON_TEMPLATE_CONTAINS), &["<error>"], "JSON template contains trailing input: <error>"),
        (Template::Text(m::JSON_RENDERED_INPUT), &["<error>"], "JSON rendered input contains trailing input: <error>"),
        (Template::Text(m::JSON_NESTING_DEPTH), &["<MAXIMUM_NESTING_DEPTH>"], "JSON nesting depth exceeds the maximum of <MAXIMUM_NESTING_DEPTH>"),
        (Template::Text(m::DUPLICATE_INCLUDE_VARIABLE), &["<variable>"], "duplicate include variable: <variable>"),
        (Template::Text(m::DUPLICATE_EXCLUDE_VARIABLE), &["<variable>"], "duplicate exclude variable: <variable>"),
        (Template::Text(m::VARIABLE_APPEARS_IN), &["<variable>"], "variable appears in both include and exclude filters: <variable>"),
        (Template::Text(m::VARIABLE_HAS_MULTIPLE), &["<occurrence>"], "variable has multiple structural occurrences: <occurrence>"),
        (Template::Text(m::TEMPLATE_FRONTMATTER_IS), &["<label>", "<error>"], "<label> template frontmatter is invalid: <error>"),
        (Template::Text(m::RAW_TEXT_TEMPLATE), &["<error>"], "raw-text template frontmatter is invalid: <error>"),
        (Template::Text(m::CANDIDATE_BYTES), &["<message>", "<span>", "<span2>"], "<message> (candidate bytes <span>..<span2>)"),
        (Template::Text(m::EXTRACTION_DOES_NOT), &["<label>"], "<label> extraction does not support Jinja statements or comments"),
        (Template::Text(m::STRING_CHANGED_TYPE), &["<format>", "<kind>"], "<format> string <kind> changed type"),
        (Template::Text(m::VALUE_DOES_NOT), &["<format>"], "<format> value does not match the known template"),
        (Template::Text(m::KEYS_DO_NOT), &["<format>", "<format2>"], "<format> <format2> keys do not match the known template"),
        (Template::Text(m::LENGTH_DOES_NOT), &["<format>", "<kind>"], "<format> <kind> length does not match the known template"),
        (Template::Text(m::EXTRACTION_EXCEEDED_THE), &["<format>", "<maximum>"], "<format> extraction exceeded the maximum of <maximum> occurrences"),
        (Template::Text(m::PLACEHOLDERS_IN_KEYS), &["<description>"], "<description>; placeholders in keys are unsupported"),
        (Template::Text(m::TOML_NESTING_DEPTH), &["<MAXIMUM_NESTING_DEPTH>"], "TOML nesting depth exceeds the maximum of <MAXIMUM_NESTING_DEPTH>"),
        (Template::Text(m::TOML_TEMPLATE_IS), &["<message>"], "TOML template is not a supported known document: <message>"),
        (Template::Text(m::TOML_PARSER_REJECTED), &["<message>"], "TOML parser rejected rendered input: <message>"),
        (Template::Text(m::TEMPLATE_FRONTMATTER_IS_2), &["<error>"], "template frontmatter is not supported: <error>"),
        (Template::Text(m::STRIPPED_RENDERED_XML), &["<prefix>", "<prefix2>", "<prefix3>"], "stripped rendered XML preamble bytes 0..<prefix> (line <prefix2>, column <prefix3>)"),
        (Template::Text(m::VARIABLE_OCCURRENCE_WAS), &["<variable>"], "variable occurrence was not observed in rendered XML: <variable>"),
        (Template::Text(m::RENDERED_XML_ELEMENT), &["<template>", "<rendered>"], "rendered XML element does not match template structure: expected <template>, found <rendered>"),
        (Template::Text(m::RENDERED_XML_ATTRIBUTES), &["<template>"], "rendered XML attributes do not match template element <template>"),
        (Template::Text(m::RENDERED_XML_CHILD), &["<template>"], "rendered XML child structure does not match template element <template>"),
        (Template::Text(m::RENDERED_XML_NODE), &["<template>"], "rendered XML node structure does not match template element <template>"),
        (Template::Text(m::XML_EXTRACTION_EXCEEDED), &["<MAX_XML_OCCURRENCES>"], "XML extraction exceeded the maximum of <MAX_XML_OCCURRENCES> occurrences"),
        (Template::Text(m::XML_PARSER_REJECTED), &["<error>"], "XML parser rejected input: <error>"),
        (Template::Text(m::INVALID_XML_ENTITY), &["<error>"], "invalid XML entity: <error>"),
        (Template::Text(m::INVALID_XML_TEXT), &["<error>"], "invalid XML text: <error>"),
        (Template::Text(m::INVALID_XML_TEXT_2), &["<error>"], "invalid XML text entity: <error>"),
        (Template::Text(m::INVALID_XML_CDATA), &["<error>"], "invalid XML CDATA: <error>"),
        (Template::Text(m::XML_NAME_IS), &["<error>"], "XML name is not valid UTF-8: <error>"),
        (Template::Text(m::INVALID_XML_ATTRIBUTE), &["<error>"], "invalid XML attribute: <error>"),
        (Template::Text(m::INVALID_XML_ATTRIBUTE_2), &["<error>"], "invalid XML attribute value: <error>"),
        (Template::Text(m::XML_NESTING_DEPTH), &["<MAXIMUM_NESTING_DEPTH>"], "XML nesting depth exceeds the maximum of <MAXIMUM_NESTING_DEPTH>"),
        (Template::Text(m::YAML_NESTING_DEPTH), &["<MAXIMUM_NESTING_DEPTH>"], "YAML nesting depth exceeds the maximum of <MAXIMUM_NESTING_DEPTH>"),
        (Template::Text(m::DUPLICATE_YAML_MAPPING), &["<key>"], "duplicate YAML mapping key: <key>"),
        (Template::Text(m::YAML_TEMPLATE_IS), &["<message>"], "YAML template is not a supported known document: <message>"),
        (Template::Text(m::YAML_PARSER_REJECTED), &["<message>"], "YAML parser rejected rendered input: <message>"),
        (Template::Text(m::OF_THE_PASS), &["<located>", "<located2>", "<pass>"], "<located>:<located2> of the pass <pass> input"),
        (Template::Text(crate::codes::ERR_VAL_DUPLICATE.message()), &["<variable>"], "duplicate frontmatter variable declaration: <variable>"),
        (Template::Text(crate::codes::ERR_VAL_UNDECLARED_TOKEN.message()), &["<variable>"], "undeclared referenced token: <variable>"),
        (Template::Text(crate::codes::ERR_JSON_LEGACY_NON_STRING.message()), &["<name>"], "legacy JSON escape mode requires a string value for quoted placeholder `<name>`"),
        (Template::Text(crate::codes::ERR_JSON_MODE_INCLUDE_CONFLICT.message()), &["<resolved_path>", "<serde_json>", "<path>", "<serde_json2>"], "included template JSON escape mode conflicts with root: root `<resolved_path>` uses effective mode `<serde_json>`, but included template `<path>` declares `<serde_json2>`; included templates must match the root mode"),
        (Template::Builder(unbound), &["<variable>"], "unbound variable: <variable>"),
        (Template::Text(crate::codes::ERR_VAL_EXTRA_INPUT.message()), &["<variable>"], "extra provided variable: <variable>"),
        (Template::Builder(root_frontmatter), &["<resolved_path>"], "root template has no frontmatter; run `sc-compose frontmatter-init <resolved_path>`"),
        (Template::Builder(included_frontmatter), &["<path>"], "included file has no frontmatter; run `sc-compose frontmatter-init <path>`"),
        (Template::Text(crate::codes::INFO_VAL_DEFAULT_USED.message()), &["<variable>", "<value_json>"], "variable <variable> not provided, using default: <value_json>"),
        (Template::Text(crate::codes::ERR_VAL_MISSING_REQUIRED.message()), &["<variable>"], "missing required variable: <variable>"),
        (Template::Text(crate::codes::ERR_VAL_MISSING_NESTED_FIELD.message()), &["<missing_path>"], "missing required nested field: <missing_path>"),
        (Template::Text(crate::codes::ERR_VAL_SHAPE_MISMATCH.message()), &["<variable>", "<at_path>"], "required nested field path <variable> expected an object at <at_path>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let rendered = match template {
                Template::Text(template) => {
                    let values: Vec<&dyn Display> =
                        args.iter().map(|arg| arg as &dyn Display).collect();
                    sc_error::fill(template, &values)
                }
                Template::Builder(build) => build(args),
            };
            assert_eq!(rendered, *expected);
            assert!(!rendered.contains('{'), "{rendered}");
        }
    }
}
