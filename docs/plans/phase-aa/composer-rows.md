# Composer code rows (phase aa, wave 2): sc-composer `codes.rs`

Source: v1.9.0 `crates/sc-composer/src/diagnostics/code_table.rs` (wire, class, declaration order) and the message constants in `messages.rs`. 96 v1.9.0 rows; rows 19-24 (`WARN_CONFIG_*` file/key/root/value) move to sc-compose-config (decision comp-phase-aa.3, scope branch), so `codes.rs` declares 90 rows. Wire = ident = v1.9.0 `DiagnosticCode::as_str()`. Constructor = wire lower-cased (`err_resolve_not_found`). Severity: `WARN_*` Warning, `INFO_*` Info, all others Error; `with_severity` overrides at the policy sites in `composer-sites.md`. Row hint is `""` for every composer row: structured `RecoveryHint` values stay as the `RecoveryHints` detail attached at the sites (W2.4 contract), so no hint text is lost. `{detail}` rows carry the call-site text (multi-message codes, run-time messages); a site passes `fill(CONST, ..)` text as `detail`.

| # | wire | ctor | params | class | severity | message | v1.9.0 hint kinds at sites |
|---|---|---|---|---|---|---|---|
| 1 | ERR_RESOLVE_NOT_FOUND | err_resolve_not_found | detail | RESOLVE | Error | `{detail}` | InspectPath |
| 2 | ERR_RESOLVE_ESCAPE | err_resolve_escape | path | RESOLVE | Error | `template path escapes configured roots: {path}` |  |
| 3 | ERR_RESOLVE_AMBIGUOUS | err_resolve_ambiguous | kind,name | RESOLVE | Error | `multiple {kind} profiles named `{name}` matched; specify a runtime` |  |
| 4 | ERR_INCLUDE_ESCAPE | err_include_escape | detail | INCLUDE | Error | `{detail}` |  |
| 5 | ERR_INCLUDE_NOT_FOUND | err_include_not_found | detail | INCLUDE | Error | `{detail}` |  |
| 6 | ERR_INCLUDE_PERMISSION_DENIED | err_include_permission_denied | detail | INCLUDE | Error | `{detail}` |  |
| 7 | ERR_INCLUDE_IS_A_DIRECTORY | err_include_is_a_directory | detail | INCLUDE | Error | `{detail}` |  |
| 8 | ERR_INCLUDE_FILESYSTEM_LOOP | err_include_filesystem_loop | detail | INCLUDE | Error | `{detail}` |  |
| 9 | ERR_INCLUDE_CYCLE | err_include_cycle | path | INCLUDE | Error | `include cycle detected at {path}` |  |
| 10 | ERR_INCLUDE_DEPTH | err_include_depth | max | INCLUDE | Error | `include depth exceeded maximum of {max}` |  |
| 11 | ERR_INCLUDE_DYNAMIC_UNRESOLVED | err_include_dynamic_unresolved |  | INCLUDE | Error | `include target is dynamic or malformed; enumerate a static @<path> candidate` |  |
| 12 | ERR_VAL_OBJECT_SHAPE | err_val_object_shape | detail | VALIDATION | Error | `{detail}` |  |
| 13 | ERR_VAL_NESTED_ARRAY_UNSUPPORTED | err_val_nested_array_unsupported | detail | VALIDATION | Error | `{detail}` |  |
| 14 | ERR_VAL_DUPLICATE | err_val_duplicate | name | VALIDATION | Error | `duplicate frontmatter variable declaration: {name}` | ReviewConfiguration |
| 15 | WARN_VAL_CONFLICTING_DEFAULT_SECTIONS | warn_val_conflicting_default_sections |  | NOTICE | Warning | `frontmatter contains both `defaults` and `input_defaults`; `input_defaults` overrides overlapping keys` |  |
| 16 | WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY | warn_config_unknown_frontmatter_key | key | NOTICE | Warning | `unknown frontmatter key `{key}` is ignored; put custom data under `metadata`` |  |
| 17 | WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK | warn_config_single_pass_all_fallback |  | NOTICE | Warning | `--all requested for a template without stacked headers; proceeding in single-pass mode` |  |
| 18 | WARN_BEADS_STAGING_CLEANUP | warn_beads_staging_cleanup | path,error | NOTICE | Warning | `could not remove staging directory {path}: {error}` |  |
| 19 | WARN_CONFIG_FILE_UNPARSABLE | MOVES to sc-compose-config | | NOTICE | Warning | (config planner defines) | |
| 20 | WARN_CONFIG_FILE_UNREADABLE | MOVES to sc-compose-config | | NOTICE | Warning | (config planner defines) | |
| 21 | WARN_CONFIG_UNKNOWN_KEY | MOVES to sc-compose-config | | NOTICE | Warning | (config planner defines) | |
| 22 | WARN_CONFIG_ROOT_MISSING | MOVES to sc-compose-config | | NOTICE | Warning | (config planner defines) | |
| 23 | WARN_CONFIG_ROOT_NOT_FOLDER | MOVES to sc-compose-config | | NOTICE | Warning | (config planner defines) | |
| 24 | WARN_CONFIG_INVALID_VALUE | MOVES to sc-compose-config | | NOTICE | Warning | (config planner defines) | |
| 25 | WARN_LINT_REDUNDANT_FILTER_CHAIN | warn_lint_redundant_filter_chain |  | NOTICE | Warning | `redundant filter chain `frontmatter_safe | yaml_safe`; recommendation: use `yaml_safe` alone` |  |
| 26 | WARN_JSON_LEGACY_ESCAPE_MODE | warn_json_legacy_escape_mode | detail | NOTICE | Warning | `{detail}` |  |
| 27 | WARN_JSON_QUOTED_PLACEHOLDER | warn_json_quoted_placeholder | name | NOTICE | Warning | `quoted JSON placeholder `{name}` is too complex to classify safely; migrate to a bare placeholder or an explicit raw JSON field` |  |
| 28 | ERR_JSON_MODE_CONTRACT | err_json_mode_contract | name | VALIDATION | Error | `quoted JSON placeholder `{name}` is incompatible with auto escape mode; migrate to a bare placeholder. See docs/migration/json-escape-mode.md` |  |
| 29 | ERR_JSON_MODE_INCLUDE_CONFLICT | err_json_mode_include_conflict | root,root_mode,included,included_mode | VALIDATION | Error | `included template JSON escape mode conflicts with root: root `{root}` uses effective mode `{root_mode}`, but included template `{included}` declares `{included_mode}`; included templates must match the root mode` |  |
| 30 | ERR_VAL_EMPTY | err_val_empty |  | VALIDATION | Error | `template body is empty` |  |
| 31 | ERR_VAL_MISSING_FRONTMATTER | err_val_missing_frontmatter | detail | VALIDATION | Error | `{detail}` |  |
| 32 | ERR_VAL_MISSING_REQUIRED | err_val_missing_required | detail | VALIDATION | Error | `{detail}` |  |
| 33 | ERR_VAL_MISSING_NESTED_FIELD | err_val_missing_nested_field | detail | VALIDATION | Error | `{detail}` |  |
| 34 | ERR_VAL_SHAPE_MISMATCH | err_val_shape_mismatch | detail | VALIDATION | Error | `{detail}` |  |
| 35 | ERR_VAL_ARRAY_SHAPE_MISMATCH | err_val_array_shape_mismatch | detail | VALIDATION | Error | `{detail}` |  |
| 36 | ERR_VAL_UNDECLARED_TOKEN | err_val_undeclared_token | name | VALIDATION | Error | `undeclared referenced token: {name}` |  |
| 37 | ERR_VAL_EXTRA_INPUT | err_val_extra_input | name | VALIDATION | Error | `extra provided variable: {name}` |  |
| 38 | ERR_VAL_UNBOUND_VARIABLE | err_val_unbound_variable | name | VALIDATION | Error | `unbound variable: {name}` |  |
| 39 | INFO_VAL_DEFAULT_USED | info_val_default_used | name,value | NOTICE | Info | `variable {name} not provided, using default: {value}` |  |
| 40 | ERR_RENDER_STDIN_DOUBLE_READ | err_render_stdin_double_read |  | RENDER | Error | `guidance and prompt cannot both read from stdin` |  |
| 41 | ERR_RENDER_TEMPLATE | err_render_template | detail | RENDER | Error | `{detail}` |  |
| 42 | ERR_RENDER_RAISED | err_render_raised | detail | RENDER | Error | `{detail}` |  |
| 43 | ERR_RENDER_WRITE | err_render_write | detail | RENDER | Error | `{detail}` | InspectPath |
| 44 | ERR_RENDER_APPEND_NOT_OBJECT | err_render_append_not_object | detail | RENDER | Error | `{detail}` | InspectInput |
| 45 | ERR_RENDER_APPEND_NO_FINAL_NEWLINE | err_render_append_no_final_newline | detail | RENDER | Error | `{detail}` | InspectPath |
| 46 | ERR_CONFIG_READONLY | err_config_readonly | detail | CONFIG | Error | `{detail}` | InspectPath |
| 47 | ERR_CONFIG_MODE | err_config_mode | detail | CONFIG | Error | `{detail}` | ReviewConfiguration,RunCommand |
| 48 | ERR_JSON_ESCAPE_MODE_NON_JSON | err_json_escape_mode_non_json |  | VALIDATION | Error | `JSON escape mode is only valid for JSON templates` |  |
| 49 | ERR_JSON_LEGACY_NON_STRING | err_json_legacy_non_string | name | VALIDATION | Error | `legacy JSON escape mode requires a string value for quoted placeholder `{name}`` |  |
| 50 | ERR_RENDER_JSON_MALFORMED | err_render_json_malformed | detail | RENDER | Error | `{detail}` | InspectInput |
| 51 | ERR_RENDER_JSON_DEPTH_LIMIT | err_render_json_depth_limit | limit,line,column,offset | RENDER | Error | `rendered JSON exceeds the maximum nesting depth of {limit} at line {line}, column {column}, byte offset {offset}` |  |
| 52 | ERR_CONFIG_READ | err_config_read | detail | CONFIG | Error | `{detail}` | InspectInput,InspectPath |
| 53 | ERR_CONFIG_PARSE | err_config_parse | detail | CONFIG | Error | `{detail}` | InspectInput,InspectPath,ReviewConfiguration |
| 54 | ERR_CONFIG_VARFILE | err_config_varfile | detail | CONFIG | Error | `{detail}` |  |
| 55 | ERR_CONFIG_PACK_NOT_FOUND | err_config_pack_not_found | detail | CONFIG | Error | `{detail}` | RunCommand |
| 56 | ERR_CONFIG_HELP_TOPIC_NOT_FOUND | err_config_help_topic_not_found | detail | CONFIG | Error | `{detail}` | RunCommand |
| 57 | ERR_CONFIG_PACK_NOT_RENDERABLE | err_config_pack_not_renderable | detail | CONFIG | Error | `{detail}` |  |
| 58 | ERR_CONFIG_TEMPLATE_EXISTS | err_config_template_exists | detail | CONFIG | Error | `{detail}` | ReviewConfiguration |
| 59 | ERR_EXTRACT_INVALID_REQUEST | err_extract_invalid_request | detail | CONFIG | Error | `{detail}` | ReviewConfiguration |
| 60 | ERR_EXTRACT_MALFORMED | err_extract_malformed | detail | EXTRACT | Error | `{detail}` |  |
| 61 | ERR_EXTRACT_UNSUPPORTED | err_extract_unsupported | detail | EXTRACT | Error | `{detail}` |  |
| 62 | ERR_EXTRACT_AMBIGUOUS | err_extract_ambiguous | detail | EXTRACT | Error | `{detail}` |  |
| 63 | WARN_EXTRACT_NOT_OBSERVED | warn_extract_not_observed | variable | NOTICE | Warning | `variable occurrence was not observed in rendered XML: {variable}` |  |
| 64 | WARN_EXTRACT_LOW_CONFIDENCE | warn_extract_low_confidence | detail | NOTICE | Warning | `{detail}` |  |
| 65 | WARN_EXTRACT_DIRTY_PREFIX_STRIPPED | warn_extract_dirty_prefix_stripped | bytes,line,column | NOTICE | Warning | `stripped rendered XML preamble bytes 0..{bytes} (line {line}, column {column})` |  |
| 66 | ERR_EXTRACT_JSON_MALFORMED | err_extract_json_malformed | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 67 | ERR_EXTRACT_JSON_DUPLICATE_KEY | err_extract_json_duplicate_key | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 68 | ERR_EXTRACT_JSON_PATH_MISSING | err_extract_json_path_missing | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 69 | ERR_EXTRACT_JSON_SHAPE_MISMATCH | err_extract_json_shape_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 70 | ERR_EXTRACT_JSON_VALUE_UNSUPPORTED | err_extract_json_value_unsupported | detail | EXTRACT | Error | `{detail}` | UnsupportedConstruct |
| 71 | ERR_EXTRACT_JSON_AMBIGUOUS | err_extract_json_ambiguous | detail | EXTRACT | Error | `{detail}` | DisambiguateOccurrences |
| 72 | ERR_EXTRACT_TEMPLATE_UNSUPPORTED | err_extract_template_unsupported | detail | EXTRACT | Error | `{detail}` | UnsupportedConstruct |
| 73 | ERR_EXTRACT_RAW_STATIC_MISMATCH | err_extract_raw_static_mismatch | detail | EXTRACT | Error | `{detail}` |  |
| 74 | ERR_EXTRACT_XML_ELEMENT_MISMATCH | err_extract_xml_element_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 75 | ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH | err_extract_xml_attribute_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 76 | ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH | err_extract_xml_child_structure_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 77 | ERR_EXTRACT_XML_STATIC_MISMATCH | err_extract_xml_static_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 78 | ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED | err_extract_xml_control_flow_unsupported | detail | EXTRACT | Error | `{detail}` |  |
| 79 | ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME | err_extract_xml_dynamic_element_name | detail | EXTRACT | Error | `{detail}` |  |
| 80 | ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED | err_extract_xml_namespace_unsupported | detail | EXTRACT | Error | `{detail}` |  |
| 81 | ERR_EXTRACT_FORMAT_UNSUPPORTED | err_extract_format_unsupported | detail | EXTRACT | Error | `{detail}` |  |
| 82 | ERR_EXTRACT_YAML_MALFORMED | err_extract_yaml_malformed | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 83 | ERR_EXTRACT_YAML_DUPLICATE_KEY | err_extract_yaml_duplicate_key | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 84 | ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED | err_extract_yaml_alias_unsupported | detail | EXTRACT | Error | `{detail}` |  |
| 85 | ERR_EXTRACT_YAML_DOCUMENT_STREAM | err_extract_yaml_document_stream | detail | EXTRACT | Error | `{detail}` |  |
| 86 | ERR_EXTRACT_YAML_PATH_MISSING | err_extract_yaml_path_missing | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 87 | ERR_EXTRACT_YAML_SHAPE_MISMATCH | err_extract_yaml_shape_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 88 | ERR_EXTRACT_YAML_VALUE_UNSUPPORTED | err_extract_yaml_value_unsupported | detail | EXTRACT | Error | `{detail}` | UnsupportedConstruct |
| 89 | ERR_EXTRACT_YAML_AMBIGUOUS | err_extract_yaml_ambiguous | detail | EXTRACT | Error | `{detail}` | DisambiguateOccurrences |
| 90 | ERR_EXTRACT_TOML_MALFORMED | err_extract_toml_malformed | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 91 | ERR_EXTRACT_INPUT_LIMIT | err_extract_input_limit | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 92 | ERR_EXTRACT_TOML_DUPLICATE_KEY | err_extract_toml_duplicate_key | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 93 | ERR_EXTRACT_TOML_PATH_MISSING | err_extract_toml_path_missing | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 94 | ERR_EXTRACT_TOML_SHAPE_MISMATCH | err_extract_toml_shape_mismatch | detail | EXTRACT | Error | `{detail}` | InspectInput |
| 95 | ERR_EXTRACT_TOML_VALUE_UNSUPPORTED | err_extract_toml_value_unsupported | detail | EXTRACT | Error | `{detail}` | UnsupportedConstruct |
| 96 | ERR_EXTRACT_TOML_AMBIGUOUS | err_extract_toml_ambiguous | detail | EXTRACT | Error | `{detail}` | DisambiguateOccurrences |
