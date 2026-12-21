//! Every message template renders the text its former `format!` produced.

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use crate::messages as m;

    enum Template {
        Text(&'static str),
    }

    /// `(template, sample arguments, text the former format! produced)`.
    #[rustfmt::skip]
    const ROWS: &[(Template, &[&str], &str)] = &[
        (Template::Text(crate::codes::ERR_INCLUDE_DEPTH.message()), &["<max_depth>"], "include depth exceeded maximum of <max_depth>"),
        (Template::Text(crate::codes::ERR_INCLUDE_CYCLE.message()), &["<path>"], "include cycle detected at <path>"),
        (Template::Text(m::DUPLICATE_KEY_IN_EXTRACTED_INPUT), &["<key>"], "duplicate key in extracted input: <key>"),
        (Template::Text(m::DUPLICATE_MAPPING_KEY), &["<key>"], "duplicate mapping key `<key>`"),
        (Template::Text(m::EXPECTED_RENDER_CONTEXTS), &["<parsed>", "<parsed2>", "<contexts>"], "expected <parsed> render contexts for <parsed2> passes, got <contexts>"),
        (Template::Text(m::RENDER_CONTEXT_PASS), &["<context_pass_number>", "<header_pass_number>"], "render context pass <context_pass_number> does not match header pass <header_pass_number>"),
        (Template::Text(m::WRITE_TEMPLATE_LINT), &["<kind>", "<path>"], "write template lint <kind> report: <path>"),
        (Template::Text(m::DOCTYPE_HTML_HTML), &["<escape>", "<escape2>", "<escape3>", "<escape4>", "<count>", "<escape5>", "<escape6>", "<escape7>", "<escape8>", "<escape9>"], "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>sc-lint <escape></title></head><body><h1>sc-lint report</h1><dl><dt>Command</dt><dd><escape2></dd><dt>Status</dt><dd class=\"<escape3>\"><escape4></dd><dt>Findings</dt><dd><count></dd><dt>Raw payload</dt><dd><a href=\"<escape5>\"><escape6></a></dd></dl><h2>Diagnostics</h2><pre><escape7></pre><h2>Findings</h2><pre><escape8></pre><details><summary>Full JSON envelope</summary><pre><escape9></pre></details></body></html>"),
        (Template::Text(m::AFTER_RENDER_PASS), &["<diagnostic>", "<pass_number>"], "<diagnostic> (after render pass <pass_number>)"),
        (Template::Text(crate::codes::ERR_RENDER_JSON_DEPTH_LIMIT.message()), &["<MAX_JSON_NESTING_DEPTH>", "<line>", "<column>", "<byte_offset>"], "rendered JSON exceeds the maximum nesting depth of <MAX_JSON_NESTING_DEPTH> at line <line>, column <column>, byte offset <byte_offset>"),
        (Template::Text(m::EXPLICIT_CALLER_VALUES), &["<explicit>", "<format_context_names>", "<environment>", "<format_context_names2>", "<template_pack_defaults>", "<format_context_names3>", "<root_defaults>", "<format_context_names4>", "<included_defaults>", "<format_context_names5>"], "<explicit> explicit caller values<format_context_names>; <environment> environment values<format_context_names2>; <template_pack_defaults> template-pack defaults<format_context_names3>; <root_defaults> root frontmatter defaults<format_context_names4>; <included_defaults> included frontmatter defaults<format_context_names5>"),
        (Template::Text(m::UNDEFINED_VARIABLE), &["<expression>"], "undefined variable: <expression>"),
        (Template::Text(m::UNDEFINED_VALUE), &[], "undefined value"),
        (Template::Text(crate::codes::ERR_RESOLVE_ESCAPE.message()), &["<candidate>"], "template path escapes configured roots: <candidate>"),
        (Template::Text(m::FAILED_TO_EDIT), &["<path>"], "failed to edit template: <path>"),
        (Template::Text(m::VALUES_NOT_FOUND), &["<missing>"], "values not found in file: <missing>. Check for typos or differences in whitespace/encoding."),
        (Template::Text(m::VALUES_COULD_NOT), &["<unavailable>"], "values could not be substituted without overlap: <unavailable>. Check for typos, duplicate literal assignments, or overlapping replacements."),
        (Template::Text(crate::codes::ERR_JSON_MODE_CONTRACT.message()), &["<expression>"], "quoted JSON placeholder `<expression>` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md"),
        (Template::Text(crate::codes::WARN_JSON_QUOTED_PLACEHOLDER.message()), &["<expression>"], "quoted JSON placeholder `<expression>` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field"),
        (Template::Text(m::ENVIRONMENT_VARIABLE), &["<name>"], "environment variable `<name>`"),
        (Template::Text(m::INVALID_LINT_ROOT), &[], "invalid template lint root"),
        (Template::Text(m::DEPLOYED_FILE_IS), &["<deployed_path>"], "deployed file is not valid UTF-8 text: <deployed_path>"),
        (Template::Text(m::USE_ONE_OF), &["<BUILTIN_VARIABLE_NAMES>"], "use one of <BUILTIN_VARIABLE_NAMES>"),
        (Template::Text(m::FAILED_TO_WRITE), &["<output>"], "failed to write <output>"),
        (Template::Text(m::FAILED_TO_OPEN), &["<output>"], "failed to open <output>"),
        (Template::Text(m::FAILED_TO_INSPECT), &["<output>"], "failed to inspect append target <output>"),
        (Template::Text(m::FAILED_TO_PARSE), &["<template_path>"], "failed to parse checked JSON from template <template_path>"),
        (Template::Text(m::FAILED_TO_APPEND), &["<rollback_error>", "<escape_human_text>"], "failed to append JSON record; rollback also failed (<rollback_error>); a partial last line may remain; inspect and restore the append target <escape_human_text>"),
        (Template::Text(m::FAILED_TO_READ_4), &["<output>"], "failed to read <output>"),
        (Template::Text(m::FAILED_TO_HASH), &["<path>"], "failed to hash template <path>"),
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
        (Template::Text(m::FAILED_TO_PARSE_2), &["<block_line>"], "failed to parse YAML frontmatter block starting at line <block_line>"),
        (Template::Text(crate::codes::WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY.message()), &["<key>"], "unknown frontmatter key `<key>` is ignored; put custom data under `metadata`"),
        (Template::Text(crate::codes::ERR_EXTRACT_JSON_PATH_MISSING.message()), &["<name>", "<path>", "<missing_key_kind>", "<key>"], "<name> path <path> is missing <missing_key_kind> key <key>"),
        (Template::Text(m::INPUT_IS_BYTES), &["<format>", "<label>", "<source>", "<maximum_bytes>"], "<format> <label> input is <source> bytes; maximum is <maximum_bytes> bytes"),
        (Template::Text(m::JSON_TEMPLATE_IS), &[], "JSON template is not a supported known document"),
        (Template::Text(m::JSON_PARSER_REJECTED), &[], "JSON parser rejected rendered input"),
        (Template::Text(m::JSON_TEMPLATE_CONTAINS), &[], "JSON template contains trailing input"),
        (Template::Text(m::JSON_RENDERED_INPUT), &[], "JSON rendered input contains trailing input"),
        (Template::Text(m::JSON_NESTING_DEPTH), &["<MAXIMUM_NESTING_DEPTH>"], "JSON nesting depth exceeds the maximum of <MAXIMUM_NESTING_DEPTH>"),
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
        (Template::Text(m::TOML_TEMPLATE_IS), &[], "TOML template is not a supported known document"),
        (Template::Text(m::TOML_PARSER_REJECTED), &[], "TOML parser rejected rendered input"),
        (Template::Text(m::TEMPLATE_FRONTMATTER_IS_2), &[], "template frontmatter is not supported"),
        (Template::Text(crate::codes::WARN_EXTRACT_DIRTY_PREFIX_STRIPPED.message()), &["<prefix>", "<prefix2>", "<prefix3>"], "stripped rendered XML preamble bytes 0..<prefix> (line <prefix2>, column <prefix3>)"),
        (Template::Text(crate::codes::WARN_EXTRACT_NOT_OBSERVED.message()), &["<variable>"], "variable occurrence was not observed in rendered XML: <variable>"),
        (Template::Text(crate::codes::ERR_EXTRACT_XML_ELEMENT_MISMATCH.message()), &["<template>", "<rendered>"], "rendered XML element does not match template structure: expected <template>, found <rendered>"),
        (Template::Text(crate::codes::ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH.message()), &["<template>"], "rendered XML attributes do not match template element <template>"),
        (Template::Text(crate::codes::ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH.message()), &["child", "<template>"], "rendered XML child structure does not match template element <template>"),
        (Template::Text(crate::codes::ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH.message()), &["node", "<template>"], "rendered XML node structure does not match template element <template>"),
        (Template::Text(m::XML_EXTRACTION_EXCEEDED), &["<MAX_XML_OCCURRENCES>"], "XML extraction exceeded the maximum of <MAX_XML_OCCURRENCES> occurrences"),
        (Template::Text(m::XML_PARSER_REJECTED), &[], "XML parser rejected input"),
        (Template::Text(m::INVALID_XML_ENTITY), &[], "invalid XML entity"),
        (Template::Text(m::INVALID_XML_TEXT), &[], "invalid XML text"),
        (Template::Text(m::INVALID_XML_TEXT_2), &[], "invalid XML text entity"),
        (Template::Text(m::INVALID_XML_CDATA), &[], "invalid XML CDATA"),
        (Template::Text(m::XML_NAME_IS), &[], "XML name is not valid UTF-8"),
        (Template::Text(m::INVALID_XML_ATTRIBUTE), &[], "invalid XML attribute"),
        (Template::Text(m::INVALID_XML_ATTRIBUTE_2), &[], "invalid XML attribute value"),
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
        (Template::Text(crate::codes::ERR_VAL_EXTRA_INPUT.message()), &["<variable>"], "extra provided variable: <variable>"),
        (Template::Text(crate::codes::INFO_VAL_DEFAULT_USED.message()), &["<variable>", "<value_json>"], "variable <variable> not provided, using default: <value_json>"),
        (Template::Text(crate::codes::ERR_VAL_MISSING_REQUIRED.message()), &["<variable>"], "missing required variable: <variable>"),
        (Template::Text(crate::codes::ERR_VAL_MISSING_NESTED_FIELD.message()), &["<missing_path>"], "missing required nested field: <missing_path>"),
        (Template::Text(crate::codes::ERR_VAL_SHAPE_MISMATCH.message()), &["<variable>", "<at_path>"], "required nested field path <variable> expected an object at <at_path>"),
    ];

    #[test]
    fn templates_render_their_former_format_output() {
        for (template, args, expected) in ROWS {
            let Template::Text(template) = template;
            let values: Vec<&dyn Display> = args.iter().map(|arg| arg as &dyn Display).collect();
            let rendered = sc_error::fill(template, &values);
            assert_eq!(rendered, *expected);
            assert!(!rendered.contains('{'), "{rendered}");
        }
    }
}
