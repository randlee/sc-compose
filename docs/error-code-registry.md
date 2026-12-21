# SC-Compose Error Code Registry

Canonical list of every stable diagnostic code (`ERR_*`, `WARN_*`, `BEADS_*`, `CLI.*`) emitted by any crate or adapter in this repo.

## Registry Rules

- Codes are stable identifiers and must not be repurposed.
- A code has one class; a family-class override at a named call site is recorded in ADR-0029 D2.
- Human-readable CLI output may vary; the code must not.
- New codes are added here; other records link here instead of restating codes.
- New codes require automated tests.

### sc-lint CLI Integration Classes (RETIRED)

Retired with the `sc-compose lint` runner (Rand ruling 2026-12-13: "We don't add sc-lint to product." and "I question why we are writing sc-lint rust code at all. We should just use sc-lint as a tool.") The only emitter of the `CLI.*`
classes below is the runner (`crates/sc-compose/src/commands/sc_lint.rs`;
`CLI.*` has no other emitter in `crates/`), so they are removed with it. The
table is kept as history; do not emit these codes.

| Code | Error family | Severity | Trigger condition | Expected primary emitter |
| --- | --- | --- | --- | --- |
| `CLI.CONFIG_ERROR` (retired) | `ScLintOutcome::ConfigError` | error | repository configuration or a required sc-lint utility is missing or malformed | sc-lint integration runner |
| `CLI.CAPABILITY_ERROR` (retired) | `ScLintOutcome::CapabilityError` | error | repository configuration is valid but the host lacks a required lint capability | sc-lint integration runner |
| `CLI.BACKEND_EXEC_FAILURE` (retired) | `ScLintOutcome::Failed` | error | an allowlisted sc-lint workflow step exits unsuccessfully | sc-lint integration runner |
| `CLI.BACKEND_PROTOCOL_ERROR` (retired) | `ScLintOutcome::Failed` or `ConfigError` | error | sc-lint returns malformed adapter JSON; missing view utilities are normalized to `CLI.CONFIG_ERROR` | sc-lint integration runner |

## Canonical Codes

| Code | Class | Severity | Trigger condition | Expected primary emitter |
| --- | --- | --- | --- | --- |
| `ERR_RESOLVE_NOT_FOUND` | `RESOLVE` | error | no matching template/profile found | `resolve_profile()`, CLI `resolve`, CLI `render` |
| `ERR_RESOLVE_ESCAPE` | `RESOLVE` | error | template path or its resolved target lies outside the allowed roots; reported in preference to not-found (ADR-0026 D1) | file resolver, CLI `render`, CLI `validate` |
| `ERR_RESOLVE_AMBIGUOUS` | `RESOLVE` | error | multiple candidates found without a disambiguating runtime | `resolve_profile()`, CLI `resolve`, CLI `render` |
| `ERR_INCLUDE_NOT_FOUND` | `INCLUDE` | error | include target cannot be resolved within the allowed roots | include engine |
| `ERR_INCLUDE_ESCAPE` | `INCLUDE` | error | include path, or the target it resolves to (including a dangling symlink target), lies outside the confinement root; reported in preference to not-found (ADR-0026 D1) | include engine |
| `ERR_INCLUDE_CYCLE` | `INCLUDE` | error | include graph revisits a file already on the active include stack | include engine |
| `ERR_INCLUDE_DEPTH` | `INCLUDE` | error | include depth exceeds configured maximum | include engine |
| `ERR_INCLUDE_DYNAMIC_UNRESOLVED` | `INCLUDE` | error | include target cannot be exhaustively enumerated as a static dependency | include engine |
| `ERR_VAL_ARGUMENT` | `VALIDATION` | error | a host-language adapter argument (Python wheel) has the wrong type or shape, including an invalid variable name | Python adapter argument conversion |
| `ERR_VAL_OBJECT_SHAPE` | `VALIDATION` | error | structured input object uses an unsupported shape such as a non-string key | structured input parsing, validation pipeline |
| `ERR_VAL_NESTED_ARRAY_UNSUPPORTED` | `VALIDATION` | reserved | legacy H2 nested-array restriction; retained for compatibility and not emitted for recursive JSON/YAML-compatible values | compatibility only |
| `ERR_VAL_DUPLICATE` | `VALIDATION` | error | duplicate frontmatter variable declaration | frontmatter normalization, validation pipeline |
| `WARN_VAL_CONFLICTING_DEFAULT_SECTIONS` | `NOTICE` | warning | frontmatter declared both `defaults` and `input_defaults`; `input_defaults` overrides overlaps | frontmatter normalization, validation pipeline |
| `WARN_LINT_REDUNDANT_FILTER_CHAIN` | `NOTICE` | warning | template applies the redundant `frontmatter_safe | yaml_safe` filter chain | CLI `validate --lint` |
| `WARN_JSON_LEGACY_ESCAPE_MODE` | `NOTICE` | warning | explicit legacy mode or a quoted JSON placeholder needs migration guidance | validation and CLI `validate --lint` |
| `WARN_JSON_QUOTED_PLACEHOLDER` | `NOTICE` | warning | a quoted JSON expression is too complex to classify safely | CLI `validate --lint`, `template-contracts` |
| `ERR_JSON_MODE_CONTRACT` | `VALIDATION` | error | an auto-mode quoted scalar placeholder is incompatible with complete-value JSON interpolation | CLI `validate --lint`, `template-contracts` |
| `ERR_JSON_MODE_INCLUDE_CONFLICT` | `VALIDATION` | error | an included template declares a JSON escape mode that conflicts with the root template's effective mode | include expansion and validation pipeline |
| `WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK` | `NOTICE` | warning | `--all` was requested for a template without stacked headers; the single pass is used as a documented fallback | CLI input/configuration layer |
| `WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY` | `NOTICE` | warning | an unrecognized top-level key in the first frontmatter block was dropped; message names the key and points to `metadata`; never changes exit code or output | frontmatter normalization, CLI `validate`/`render`, Python `parse_template_document` |
| `WARN_CONFIG_FILE_UNPARSABLE` | `NOTICE` | warning | a configuration file does not parse and is skipped; the message names the file (ADR-0027 D4) | `sc-compose-config` (ADR-0027) |
| `WARN_CONFIG_FILE_UNREADABLE` | `NOTICE` | warning | a configuration file cannot be read and is skipped; the message names the file (ADR-0027 D4) | `sc-compose-config` (ADR-0027) |
| `WARN_CONFIG_UNKNOWN_KEY` | `NOTICE` | warning | an unknown configuration key is ignored; the message names the key (ADR-0027 D4) | `sc-compose-config` (ADR-0027) |
| `WARN_CONFIG_ROOT_MISSING` | `NOTICE` | warning | an allowed root does not exist and is skipped; the message names the entry and its source (ADR-0027 D4) | `sc-compose-config` (ADR-0027) |
| `WARN_CONFIG_ROOT_NOT_FOLDER` | `NOTICE` | warning | an allowed root is not a folder and is skipped; the message names the entry and its source (ADR-0027 D4) | `sc-compose-config` (ADR-0027) |
| `WARN_BEADS_STAGING_CLEANUP` | `NOTICE` | warning | a private direct-pour staging directory could not be removed; the operation outcome is unchanged | `sc-composer-beads` direct pour |
| `WARN_CONFIG_INVALID_VALUE` | `NOTICE` | warning | an optional override key (ADR-0027 D5) has an invalid value and the built-in default applies | `sc-compose-config` (ADR-0027) |
| `ERR_VAL_EMPTY` | `VALIDATION` | error | template body is empty where composition requires content | validation pipeline |
| `ERR_VAL_MISSING_FRONTMATTER` | `VALIDATION` | warning | a root or included template file references variables but has no frontmatter block | validation pipeline |
| `ERR_VAL_MISSING_REQUIRED` | `VALIDATION` | error | required variable remains unresolved after merge | validation pipeline |
| `ERR_VAL_MISSING_NESTED_FIELD` | `VALIDATION` | error | a required nested field path is missing inside a present object value | validation pipeline |
| `ERR_VAL_SHAPE_MISMATCH` | `VALIDATION` | error | nested required-path traversal expected an object but found a scalar or array | validation pipeline |
| `ERR_VAL_ARRAY_SHAPE_MISMATCH` | `VALIDATION` | error | a required variable consumed as a list by a bare `{% for %}` loop has a non-array value; the message names the variable and received JSON type | validation pipeline; CLI `render` reports exit `2` |
| `ERR_VAL_UNDECLARED_TOKEN` | `VALIDATION` | warning/error | referenced token is not declared in frontmatter | validation pipeline |
| `ERR_VAL_EXTRA_INPUT` | `VALIDATION` | warning/error | caller provided a variable that is neither declared nor referenced | validation pipeline |
| `ERR_VAL_UNBOUND_VARIABLE` | `VALIDATION` | warning/error | referenced variable has no value binding after context/default merge | validation pipeline |
| `INFO_VAL_DEFAULT_USED` | `NOTICE` | info | variable was not provided explicitly and a default value was used | validation pipeline, CLI `validate`, CLI `render --dry-run` |
| `SC_SHA_INVALID_UTF8` | `ShaError` | error | text-file bytes cannot be strictly decoded as UTF-8 | `sc_sha::calculate_hash()` |
| `SC_SHA_INVALID_DIGEST` | `ShaError` | error | a manifest digest is not exactly 64 hexadecimal characters | `TemplateSha256::from_hex()` |
| `SC_SHA_INVALID_CANONICAL_SOURCE` | `CanonicalSourceError` | error | canonical path or URL is empty, contains control characters, or uses a backslash separator | `CanonicalTemplatePath` / `CanonicalSourceUrl` constructors |
| `SC_SHA_UNSUPPORTED_MANIFEST_SCHEMA` | `CompositionError` | error | resolved manifest schema is not supported by the hashing crate | `sc_sha::calculate_composition_hash()` |
| `SC_SHA_DUPLICATE_SOURCE` | `CompositionError` | error | caller supplied duplicate resolved-manifest nodes | `sc_sha::calculate_composition_hash()` |
| `SC_SHA_UNKNOWN_EDGE_ENDPOINT` | `CompositionError` | error | an include edge references no node in the resolved manifest | `sc_sha::calculate_composition_hash()` |
| `ERR_RENDER_STDIN_DOUBLE_READ` | `RENDER` | error | CLI attempts to consume stdin twice for guidance/prompt inputs | CLI input layer |
| `ERR_RENDER_WRITE` | `RENDER` | error | output write or output-target materialization failure | CLI output layer |
| `ERR_RENDER_TEMPLATE` | `RENDER` | error | template syntax or engine evaluation error; never reported as `ERR_RENDER_WRITE` (ADR-0026 D2) | render engine, CLI `render`, CLI `validate` |
| `ERR_RENDER_RAISED` | `RENDER` | error | template called `raise_exception(msg)`; message is `msg` verbatim, located at the calling file and line; distinct from `ERR_RENDER_TEMPLATE` | render engine, CLI `render`, CLI `validate --check-render` |
| `ERR_RENDER_APPEND_NOT_OBJECT` | `RENDER` | error | JSON Lines append rendered a non-object JSON value | CLI output layer |
| `ERR_RENDER_APPEND_NO_FINAL_NEWLINE` | `RENDER` | error | JSON Lines append target has no final newline | CLI output layer |
| `ERR_CONFIG_READONLY` | `CONFIG` | error | frontmatter rewrite or workspace update refused on read-only target | `frontmatter_init()`, `init_workspace()` |
| `ERR_CONFIG_MODE` | `CONFIG` | error | command or helper invoked in an incompatible mode, including `--append` outside `render` | CLI argument validation, `resolve_profile()`, `examples`, `templates` |
| `ERR_CONFIG_READ` | `CONFIG` | error | content is not valid UTF-8 text, or an include file name is not a valid canonical path (I/O failures are `ERR_IO`) | include engine, `verify()`, workspace helpers |
| `ERR_CONFIG_PARSE` | `CONFIG` | error | input does not parse; `details.path` names the file when it came from one | var-file/config parsing |
| `ERR_INTERNAL` | `INTERNAL` | error | a bug in the tool, including a panic caught at an adapter boundary (sc-error standard, ADR-0029 D9) | every adapter boundary |
| `ERR_ARGUMENT` | `ARGUMENT` | error | an argument has the wrong type or value; details name it, the expected value and the given value (sc-error standard) | libraries, bindings |
| `ERR_IO` | `IO` | error | an I/O operation failed; `details.path` names the path (sc-error standard) | libraries |
| `ERR_USAGE` | `USAGE` | error | the command line is invalid (sc-error standard) | CLI |
| `ERR_CONFIG_VARFILE` | `CONFIG` | error | invalid var-file shape or unsupported structure, including YAML merge keys (`<<`) rejected with a source line/column and explicit-mapping recovery guidance | var-file parsing |
| `ERR_CONFIG_PACK_NOT_FOUND` | `CONFIG` | error | named example or template pack does not exist under the selected pack root | CLI `examples`, CLI `templates` |
| `ERR_CONFIG_HELP_TOPIC_NOT_FOUND` | `CONFIG` | error | requested `sc-compose help <topic>` is not registered | CLI `help` |
| `ERR_CONFIG_PACK_NOT_RENDERABLE` | `CONFIG` | error | named pack cannot be rendered because it is ambiguous or lacks exactly one renderable root template | CLI `examples`, CLI `templates` |
| `ERR_CONFIG_TEMPLATE_EXISTS` | `CONFIG` | error | `templates add` target pack already exists | CLI `templates add` |
| `ERR_EXTRACT_INVALID_REQUEST` | `CONFIG` | error | in-memory extraction request violates source, filter, or report invariants | `sc_composer::extract()` and report construction |
| `ERR_EXTRACT_MALFORMED` | `EXTRACT` | error | rendered XML cannot be parsed as well-formed input | XML extraction engine |
| `ERR_EXTRACT_UNSUPPORTED` | `EXTRACT` | error | known template uses syntax outside the supported reversible XML subset | XML extraction engine |
| `ERR_EXTRACT_AMBIGUOUS` | `EXTRACT` | error | multiple structural interpretations remain for an extraction result | XML extraction engine and report construction; Phase I/I.2 raw-text mode |
| `ERR_EXTRACT_XML_ELEMENT_MISMATCH` | `EXTRACT` | error | rendered XML element name differs from the corresponding known-template element name | XML structural matching |
| `ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH` | `EXTRACT` | error | rendered XML attribute count or attribute-name set differs from the corresponding known-template element | XML structural matching |
| `ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH` | `EXTRACT` | error | rendered XML child markup does not match the known template's approved child structure | Phase I.3 XML block/mixed-content extraction |
| `ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED` | `EXTRACT` | error | known XML template requires unsupported control-flow reconstruction in a block/mixed-content placeholder | Phase I.3 XML block/mixed-content extraction |
| `ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME` | `EXTRACT` | error | known XML template uses a dynamic element name outside the supported fixed-name structure | Phase I.3 XML block/mixed-content extraction |
| `ERR_EXTRACT_XML_STATIC_MISMATCH` | `EXTRACT` | error | rendered XML static content does not match the known template's static content during value matching | XML extraction engine |
| `ERR_EXTRACT_RAW_STATIC_MISMATCH` | `EXTRACT` | error | rendered raw text static content does not match the known template's static content (phase Z Q5) | raw-text extraction |
| `ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED` | `EXTRACT` | error | rendered or known XML uses qualified names or namespace declarations outside the unambiguous extraction subset | XML extraction rejection |
| `WARN_EXTRACT_NOT_OBSERVED` | `NOTICE` | warning | a declared scalar occurrence is absent from the rendered XML | XML extraction engine |
| `WARN_EXTRACT_LOW_CONFIDENCE` | `NOTICE` | warning | structural or static evidence is insufficient for a high-confidence report | XML extraction engine; Phase I/I.2 raw-text mode |
| `WARN_EXTRACT_DIRTY_PREFIX_STRIPPED` | `NOTICE` | warning | rendered XML had an accepted leading text preamble removed before parsing | Phase I.4 XML dirty-prefix normalizer |

### Accepted Phase-H Cross-Format Extraction Codes

These codes are accepted by H.1 and are required implementation targets for
the owning sprint. They are deliberately distinct from the existing XML/general
codes above so format-specific parser and policy failures remain stable.

| Code | Class | Severity | Trigger condition | Expected primary emitter |
| --- | --- | --- | --- | --- |
| `ERR_EXTRACT_FORMAT_UNSUPPORTED` | `EXTRACT` | error | requested format is not enabled by the public format selector | H.3 adapter surfaces |
| `ERR_EXTRACT_TEMPLATE_UNSUPPORTED` | `EXTRACT` | error | unsupported loop, branch, dynamic key, typed placeholder, or other cross-format template syntax | H.2/H.4/H.5 adapters; Phase I/I.2 raw-text mode |
| `ERR_EXTRACT_INPUT_LIMIT` | `EXTRACT` | error | input size, depth, or occurrence limit is exceeded | H.2 JSON, H.4 YAML, H.5 TOML, and H.7 JSON/YAML/XML hardening adapters |
| `ERR_EXTRACT_JSON_MALFORMED` | `EXTRACT` | error | rendered input is not one well-formed JSON value | H.2 JSON adapter |
| `ERR_EXTRACT_JSON_DUPLICATE_KEY` | `EXTRACT` | error | a JSON object repeats a key | H.2 JSON adapter |
| `ERR_EXTRACT_JSON_PATH_MISSING` | `EXTRACT` | error | a known-template JSON path is absent | H.2 JSON adapter |
| `ERR_EXTRACT_JSON_SHAPE_MISMATCH` | `EXTRACT` | error | JSON object/array or static value differs from the known template | H.2 JSON adapter |
| `ERR_EXTRACT_JSON_VALUE_UNSUPPORTED` | `EXTRACT` | error | placeholder occurs in a key, non-string value, or structural position | H.2 JSON adapter |
| `ERR_EXTRACT_JSON_AMBIGUOUS` | `EXTRACT` | error | one variable occurs at multiple distinct JSON paths | H.2 JSON adapter/report |
| `ERR_EXTRACT_YAML_MALFORMED` | `EXTRACT` | error | rendered input is not one well-formed YAML document | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_DUPLICATE_KEY` | `EXTRACT` | error | a YAML mapping repeats a key | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED` | `EXTRACT` | error | YAML alias or anchor is present | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_DOCUMENT_STREAM` | `EXTRACT` | error | more than one YAML document is present | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_PATH_MISSING` | `EXTRACT` | error | a known-template YAML path is absent | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_SHAPE_MISMATCH` | `EXTRACT` | error | YAML mapping/sequence or static scalar differs from the known template | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_VALUE_UNSUPPORTED` | `EXTRACT` | error | placeholder occurs in a key, typed scalar, null, tag, alias, or structure | H.4 YAML adapter |
| `ERR_EXTRACT_YAML_AMBIGUOUS` | `EXTRACT` | error | one variable occurs at multiple distinct YAML paths | H.4 YAML adapter/report |
| `ERR_EXTRACT_TOML_MALFORMED` | `EXTRACT` | error | rendered input is not one well-formed TOML document | H.5 TOML adapter |
| `ERR_EXTRACT_TOML_DUPLICATE_KEY` | `EXTRACT` | error | a TOML table or document repeats a key | H.5 TOML adapter |
| `ERR_EXTRACT_TOML_PATH_MISSING` | `EXTRACT` | error | a known-template TOML path is absent | H.5 TOML adapter |
| `ERR_EXTRACT_TOML_SHAPE_MISMATCH` | `EXTRACT` | error | TOML table/array or static value differs from the known template | H.5 TOML adapter |
| `ERR_EXTRACT_TOML_VALUE_UNSUPPORTED` | `EXTRACT` | error | placeholder occurs in a key, non-string value, null-equivalent, or structure | H.5 TOML adapter |
| `ERR_EXTRACT_TOML_AMBIGUOUS` | `EXTRACT` | error | one variable occurs at multiple distinct TOML paths | H.5 TOML adapter/report |

For every Phase-H code, the serialized diagnostic uses the existing
`diagnostics[]` envelope with stable `code`, `severity`, `message`, and
optional `location` fields; the owning sprint must add the documented recovery
hint to the diagnostic detail before emitting the code. The full trigger,
recovery, path/source, and scope policy is in
`docs/phase-H/sprint-h-1-reverse-extraction-extension-contract.md`.

## Planned Diagnostic Shape

Every diagnostic record emitted under FR-8 should be compatible with this
minimum logical structure:

```json
{
  "severity": "error",
  "code": "ERR_VAL_MISSING_REQUIRED",
  "message": "missing required variable: name",
  "location": "templates/example.md.j2:12:4"
}
```

## Ownership Notes for Agents

- `ResolveError` codes are owned by resolver work in Sprint 3.
- `IncludeError` and most `ValidationError` codes are owned by include and
  validation work across Sprint 3 and Sprint 4.
- `ERR_VAL_OBJECT_SHAPE`, `ERR_VAL_SHAPE_MISMATCH`, and
  `ERR_VAL_MISSING_NESTED_FIELD` are owned by Phase HTML-Report / Sprint H1.
- `ERR_VAL_NESTED_ARRAY_UNSUPPORTED` is retained as a reserved compatibility
  code after E.1; recursive JSON/YAML-compatible values must not emit it.
- `RenderError` CLI-facing codes are owned by the Sprint 4 release-gate
  command/output verification work.
- `ConfigError` codes are shared between Sprint 2 type/error work and Sprint 4
  workspace-helper and release-gate verification work.

## Change Control

- Additions require a planning/doc update before implementation.
- Renames are forbidden once a code is used in snapshots or released CLI JSON.
- Deprecation must leave the old code documented until a full compatibility
  review removes it.

### Render, Include and JSON Codes Added After Phase H

| Code | Class | Severity | Trigger condition | Expected primary emitter |
| --- | --- | --- | --- | --- |
| `ERR_RENDER_JSON_DEPTH_LIMIT` | `RENDER` | error | the rendered JSON nests deeper than the output checker allows, so it is refused before any write | `render --append` output check |
| `ERR_RENDER_JSON_MALFORMED` | `RENDER` | error | the checked body of an `--append` template is not one JSON value | CLI `render --append` |
| `ERR_INCLUDE_PERMISSION_DENIED` | `INCLUDE` | error | an include target exists but the operating system denies reading it | include engine, resolver |
| `ERR_INCLUDE_IS_A_DIRECTORY` | `INCLUDE` | error | an include target is a directory, not a file | include engine |
| `ERR_INCLUDE_FILESYSTEM_LOOP` | `INCLUDE` | error | resolving an include path hits a filesystem symlink loop | include engine, resolver |
| `ERR_JSON_ESCAPE_MODE_NON_JSON` | `VALIDATION` | error | a JSON escape mode is declared for a template that is not a JSON template | validation pipeline |
| `ERR_JSON_LEGACY_NON_STRING` | `VALIDATION` | error | legacy JSON escape mode requires a string value for a quoted placeholder and the bound value is not a string | validation pipeline |

### Beads Composition Codes

`BEADS_*` codes identify `sc-composer-beads` conditions (`Error::code()`),
carried by `sc-compose bead` receipts and error envelopes and by the Python
adapter. The class column is the class of the code's row (`Error::class()`): a **request** error is
returned before any receipt exists ([ADR-0023](adrs/0023-beads-attach-and-by-path-pour.md));
an **execution** condition appears in a receipt (refused or failed); exit mapping: FR-7b.
The CLI reports `BEADS_GRAPH_ID_INVALID` found while parsing a
request file as a request error. Codes are stable.

| Code | Class | Trigger condition | Expected primary emitter |
| --- | --- | --- | --- |
| `BEADS_REQUEST_READ_FAILED` | request | the request file cannot be opened/read as UTF-8, including a missing non-UTF8 path whose diagnostic must remain representable (FR-24.36) | request loader, CLI `bead` |
| `BEADS_DIRECT_REQUEST_INVALID` | request | direct-pour arguments are invalid | direct pour |
| `BEADS_DIRECT_STAGING_FAILED` | execution | direct-pour staging cannot be prepared | direct pour |
| `BEADS_DIRECT_SOURCE_FAILED` | execution | direct-pour formula source cannot be found or resolved | direct pour |
| `BEADS_DIRECT_SNAPSHOT_FAILED` | execution | direct-pour source snapshot cannot be captured or written | direct pour |
| `BEADS_REQUEST_DESERIALIZATION_FAILED` | request | the request JSON is malformed or has the wrong shape (line and column refer to the request file) | request parser |
| `BEADS_RELATION_ENDPOINT_INVALID` | request | a relation endpoint lacks the `step:` or `bead:` prefix (a prefixed id that fails its grammar is `BEADS_GRAPH_ID_INVALID`) | request parser |
| `BEADS_RELATION_RULE_INVALID` | request | a formula relation sidecar is unreadable or contains an invalid option, variable, or placeholder | relation-rule expansion |
| `BEADS_UNKNOWN_SCHEMA` | request | the request `schema` is not `sc-compose/beads/v1` | request parser |
| `BEADS_FORMULA_NOT_FILE` | request | the formula path is not a regular file | path normalization |
| `BEADS_FORMULA_EXTENSION_UNSUPPORTED` | request | the rendered formula extension is not `.formula.toml` or `.formula.json` | path normalization |
| `BEADS_TEMPLATE_PATH_INVALID` | request | the template path is invalid | path normalization |
| `BEADS_OUTPUT_PATH_INVALID` | request | `rendered_formula` violates a path rule (named in the message) | path normalization |
| `BEADS_TEMPLATE_OUTSIDE_WORKING_DIR` | request | the template resolves outside `working_directory` | path normalization |
| `BEADS_OUTPUT_OUTSIDE_WORKING_DIR` | request | the output resolves outside `working_directory` (only the active registry may sit outside) | path normalization, pour |
| `BEADS_OUTPUT_PATH_SYMLINK` | request | the rendered output path is a symbolic link | path normalization |
| `BEADS_PATH_NOT_UTF8` | request | a path in the request is not valid UTF-8 | path normalization |
| `BEADS_VARIABLE_KEY_INVALID` | request | a bead variable key violates the key grammar | request parser |
| `BEADS_VARIABLE_KEY_DUPLICATE` | request | a bead variable key appears twice | request parser |
| `BEADS_VARIABLE_VALUE_INVALID` | request | a bead variable value is not a permitted scalar | request parser |
| `BEADS_FORMULA_NAME_REQUIRED` | request | a registry `pour` or `preview_pour` request has no `formula_name` | request validation |
| `BEADS_POUR_AUTH_REQUIRED` | request | persistent bead creation was requested without `pour_authorization` | request validation |
| `BEADS_POUR_AUTH_INVALID` | request | `pour_authorization` is not the accepted token | request validation |
| `BEADS_BD_UNAVAILABLE` | execution | the `bd` executable cannot be started | process runner |
| `BEADS_BD_CAPTURE_FAILED` | execution | capture or waiting fails after `bd` starts | process runner |
| `BEADS_PROCESS_ARGUMENT_INVALID` | execution | an argument cannot be passed to `bd` | process runner |
| `BEADS_PROCESS_OUTPUT_LIMIT` | execution | `bd` output exceeds the capture limit | process runner |
| `BEADS_RENDER_FAILED` | execution | the formula cannot be rendered, including a `{{{ variable }}}` with no caller value and no frontmatter default | formula renderer |
| `BEADS_COOK_FAILED` | execution | `bd cook` rejects the rendered formula; the cause names the public formula path, never the private snapshot | validate stage, graph cook |
| `BEADS_WHERE_FAILED` | execution | `bd where` fails or returns unusable output when resolving the active registry | registry resolution |
| `BEADS_FORMULA_OUTSIDE_ACTIVE_REGISTRY` | execution | a registry pour names a formula outside the active registry | registry pour |
| `BEADS_FORMULA_REGISTRY_AMBIGUOUS` | execution | the active registry has both a TOML and a JSON formula of the same name | registry pour |
| `BEADS_PREVIEW_POUR_FAILED` | execution | `bd mol pour --dry-run` fails | preview_pour stage |
| `BEADS_POUR_FAILED` | execution | `bd mol pour` fails | pour stage |
| `BEADS_GRAPH_PARENT_NOT_FOUND` | execution | the graph parent bead does not exist | attach and by-path pour |
| `BEADS_GRAPH_ID_INVALID` | execution | a parent, ref or step id violates the ADR-0023 grammar (named in the message) | attach and by-path pour; request parse in the CLI exits `3` |
| `BEADS_GRAPH_SCOPE_MISMATCH` | execution | `compose_variables` parent or ref disagrees with the top-level scope | attach and by-path pour |
| `BEADS_GRAPH_FORMULA_UNSUPPORTED` | execution | the cooked formula uses a construct graph planning cannot express (reason is a stable token) | graph planning |
| `BEADS_GRAPH_RELATION_INVALID` | execution | a request relation is invalid (its index is named) | graph planning |
| `BEADS_GRAPH_CONFLICT` | execution | a target or planned ID is unowned or has a conflicting identity; for pour/preview_pour on an existing target, reason `plan_changed` names why and directs the caller to repour | graph planning |
| `BEADS_GRAPH_EDGE_CONFLICT` | execution | an existing edge has a different type than requested | graph planning |
| `BEADS_GRAPH_EDGE_MISSING` | execution | legacy graph mode found absent edges; advanced repour adds missing declared edges | graph planning, attach |
| `BEADS_GRAPH_ATOMIC_UPDATE_UNAVAILABLE` | retired | Phase W retired this code and removed its refusal branches | advanced graph planning, attach |
| `BEADS_GRAPH_READ_FAILED` | execution | reading existing beads with `bd show` failed; large id sets are read in batches | graph planning |
| `BEADS_GRAPH_DIRTY` | execution | re-pour refused before writes because the entire database has uncommitted changes; recovery names `bd dolt commit` and `--allow-uncommitted` | graph preflight |
| `BEADS_GRAPH_DIRTY_UNKNOWN` | execution | re-pour refused before writes because bd could not determine database dirty state; details give the reason and recovery names `bd dolt commit` and `--allow-uncommitted` | graph preflight |
| `BEADS_GRAPH_APPLY_PARTIAL` | execution | sequential re-pour failed after mutations; carries applied and pending changes and a rerun hint | graph apply |
| `BEADS_GRAPH_APPLY_FAILED` | execution | a graph apply (pour) failed (execution class, failed receipt, CLI exit 2); a repour failure after writes uses `BEADS_GRAPH_APPLY_PARTIAL`; a local-plan cycle preflight also uses this code with an empty command before writes, so nothing was written | graph apply |
| `BEADS_GRAPH_APPLY_UNCONFIRMED` | execution | `bd create --graph` exited 0 but its response cannot be consumed, so beads may exist; reconcile with `bd show` before pouring again | graph apply |
| `BEADS_RECEIPT_DESERIALIZATION_FAILED` | adapter | a receipt document cannot be parsed back; an adapter-level code (`sc_composer_beads::codes::BEADS_RECEIPT_DESERIALIZATION_FAILED`) | Python adapter |
| `BEADS_OUTPUT_SERIALIZATION_FAILED` | adapter | a value the adapter returns to its caller (receipt, graph, relations) cannot be serialized; reported with stage `output`; an adapter-level code (`sc_composer_beads::codes::BEADS_OUTPUT_SERIALIZATION_FAILED`) | Python adapter |
