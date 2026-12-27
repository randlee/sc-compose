# Changelog


All notable changes to this project will be documented in this file.

## [Unreleased]

- `sc-error` and `sc-error-macros` are developed in and published from https://github.com/randlee/sc-error. sc-compose uses `sc-error` 0.2.1 from crates.io. Nothing changes for users of the CLI, the wheels or the libraries.

## [1.11.0] - 2026-12-26

### Rendered output changes

- Rendered output keeps the template's final newline. When the template text, with its includes expanded, ends with a line break, the output file and the composed text end with exactly one of the same kind (LF or CRLF). Earlier releases removed it. Expect a one-line difference where rendered files are committed, hashed or compared byte for byte; `verify` still accepts files rendered by an earlier release. `render_template`, `render_loaded_template` and `render_all`, output with a guidance or prompt block, and Beads formulas are unchanged. (#1144)

### Upgrading to `sc-error` 0.2

This affects Rust callers only. The CLI, its JSON output and exit statuses, and the Python wheels are unchanged. Every library in one build must move together: an `Error` from 0.1 and one from 0.2 are different types.

- `Error::message()` returns `Cow<'_, str>`, not `&str`. Replace `.to_owned()` with `.into_owned()`. `ErrorFields::message` is also a `Cow`.
- `Error::new` is no longer public. Call the generated constructor, or `Error::from_code(code, message)` when the code is known only at run time; `from_code` takes the complete message.
- Delete the `as` constructor clause from rows: the constructor is the lower-case code name; for a Rust keyword it is a raw identifier, for example `LOOP` gives `r#loop`. Two codes with one text need `shares`.
- `Code` and `Class` are equal when their text is equal, not when they are the same declaration. A `shares` code therefore equals the code it shares; use the new `Code::same_row` to tell them apart inside the crate that declares both.
- `ClassRow`, `CodeRow`, `Class::new` and `Code::new` are no longer public. Declare rows with `error_codes!`.
- `ErrorFields`, `Cause`, `Catalog`, `CatalogEntry` and `PlaceholderDoc` are `#[non_exhaustive]`: add `..` to patterns and a `_` arm to a `match` on `Cause`.
- A class named like a constructor (the lower-case name of a code in the same declaration, for example class `b` beside code `B`) is refused: the declaration does not compile, and the error says the name clashes with another generated name. Rename one of them; a `wire` clause keeps a renamed code's text.
- A code's text must be upper-case segments that start with a letter. A constant such as `_X` no longer compiles as a code.
- `code` in both JSON schemas may contain dots. A reader that copied the old pattern must update it before it sees such a code. No sc-compose code has a dot.
- A row without a hint gives an empty `hints` list, no longer a list with one empty text. The schema `sc-error/1` allows the empty list, which `Error::from_code` could already write. Every sc-compose code has a hint, so its CLI and wheels do not change.

### Added

- `#[detail]` before a typed parameter of `error_codes!`: the value is in the details and in the generated enum, and the message does not show it.
- `error_codes!` generates an enum with values, `#[no_alloc]` checks that conversion to `Error` cannot allocate, and `kind` generates the matching enum without values. The new `sc-error-macros` crate provides the generator; users depend on `sc-error` and do not add `sc-error-macros` themselves.
- `sc-error` 0.2.0. An `Error` is at most 64 bytes on 64-bit targets, and one with up to two typed parameters and nothing attached never allocates.
- `error_codes!` accepts typed parameters (`i32`, `i64`, `u32`, `u64`, `usize`, `f64`, `bool`, `str`, `ulid`), which also appear in `details`, and a `wire "DEVICE.LOST"` clause.
- `error_group!` declares an enum over codes from any crates, for exhaustive matching.
- `sc_error::Arg`, `sc_error::Ulid`, `Code::same_row` and `conflicting_classes`, which reports a class name that two libraries use for different things.
- `render` reports `WARN_RENDER_ESCAPED_MARKUP` when automatic escaping changes a value that contains markup. The output and the exit status do not change. Add `| safe` for trusted markup, or `| e` to keep the escaping and stop the warning. (#607)
- `lint` and `validate --lint` report values that are escaped inside a CDATA section, with the simplest fix: `WARN_LINT_CDATA_UNNEEDED` and `WARN_LINT_CDATA_ESCAPED_VALUE`. The exit status does not change.
- `sc-sha`: an identity for a set of items that does not depend on their order and can be updated from one changed item, in Rust, Python and Go: `calculate_item_hash`, `SetTotal` and `calculate_set_hash` in Rust. It is for honest data such as cache keys, not for security. (#1320)
- `ScSha`, a NuGet package with every `sc-sha` operation, for `netstandard2.1` and `net10.0` on Windows, Linux (glibc) and macOS, x64 and arm64. The NuGet package follows separately from this release: its first upload is manual. (#1320)

### Changed

- Attaching a source whose text the message repeats no longer panics in debug builds.
- `sc-error`, `sc-composer`, `sc-composer-beads`, `sc-compose-reports` and `sc-sha` build with Rust 1.94.1, down from 1.98.1. `sc-compose`, `sc-compose-config`, `sc-compose-packs` and the two template wheels still need 1.98.1, because `sc-config` declares it.
- Release binaries, wheels and the Go native libraries are built with Rust 1.101.0.

### Fixed

- Beads TOML formulas write block-set captures, macro results and safe values once instead of escaping them again (#1290). A template that puts such a value inside a quoted TOML string now writes it as is.
- A frontmatter parse error carries `line` and `column` in its details. (#240)
- A template that a Jinja `{% include %}` cannot find gets a hint to use the `@<path>` form. (#1228)
- `bead repour` without a parent says how to supply it: pass `--root` with the bead id, or set `parent` in the request. (#1253)

## [1.10.1] - 2026-12-23

First published release of the 1.10 line. It contains everything listed
under 1.10.0. Upgrading from 1.9: follow the 1.10.0 upgrade notes below.

### Fixed

- The release check accepts Linux ARM64 wheels whichever way the build tool orders their two platform tags.
- The release tag is created only after every build has passed.

## [1.10.0] - Not released

Tag v1.10.0 exists, but nothing was published: the release run stopped
because its check rejected the Linux ARM64 wheel names. Use 1.10.1.

### Upgrading from 1.9

The `sc_compose` and `sc_composer_beads` Python wheels return their own module's `ScError` value on fallible calls instead of raising a library-specific exception. Check each result with `isinstance(result, sc_compose.ScError)` or `isinstance(result, sc_composer_beads.ScError)` before using it, and read `code`, `message`, `details`, `hints`, or `to_json()` for diagnostics. Replace catches and imports of the removed `ScComposeError`, `ScRenderError`, `ScValidationError`, `ScResolveError`, `ScIncludeError`, `ScConfigError`, `InvalidVariableNameError`, and `InvalidProfileNameError` classes. The Beads `BeadComposeError` is no longer raisable or picklable; check the returned Beads `ScError` instead. Python call-signature errors still raise `TypeError`.

Replace direct construction of `VariableName`, `ProfileName`, `ConfiningRoot`, `ComposePolicy`, `PassConfig`, `ComposeRequest`, `NamedTemplateAsset`, and `LoadedTemplateRequest` with their `.create(...)` methods; likewise use `BeadComposeRequest.create(...)` in the Beads wheel. Check factory results for the appropriate module's `ScError` before passing them on. CLI JSON failure readers must also handle the `sc-error/1` document and updated error codes listed below.

### Added

- Error catalogs carry class descriptions and placeholder types and descriptions for the standard, composer, Beads and configuration codes (`classes[].description`, `placeholders[].type`/`description`; sc-error adds `PlaceholderDoc`).
- sc-compose-config adds `ConfigWarning::InvalidRoot` for an invalid allowed-roots entry; its code and message are unchanged.
- Error hints added for 107 codes.

- Error catalog files docs/errors/*.errors.json and schemas/catalog-1.json for documentation tools.

- Diagnostic deserialization no longer accepts the six moved `WARN_CONFIG_*` wires; these codes live in `sc-compose-config`.

- Added the `sc-error` shared error crate, version 0.1.0.

- Rust `ExtractFormat` and Beads `PourAuthorization` expose `ALL` and `Display` for their wire names.
- Rust `Settings::allowed_root_paths`, `BeadOperation::{pour, repour}`, and composer `lint` with `LintReport` share adapter operations.

- `sc-composer-beads` provides `ReceiptOutput`, the printed receipt envelope shared by the CLI and the wheel.

- Bundled benchmark summary and run report examples render standalone HTML charts.
- Python `validate` and `verify` accept multi-pass inputs; `verify` also accepts built-in overrides. The Rust `MultiPassPolicy::bind_resolved` binds ordered inputs to template headers.

- The unreleased `sc-compose-config` crate provides `Settings::builtin` for fileless settings.
- `sc-composer-beads` exposes `ALL`, `as_str`, and `Display` for its wire-named enums.
- Beads graph requests with `"expand_relation_rules": true` expand optional `<formula>.relations.json` sidecars into stable, deduplicated relation edges; the default is false, preserving 1.9.0 behavior.
- `sc-compose lint [<template>...]` runs the existing template analyzer for named templates, or the repository template-contract sweep with no template. The Python wheel exposes the same behavior as `sc_compose.lint_templates()`.
- Beads composition requests accept optional `allowed_roots` for confined template reads. Output and Beads operations remain confined to the working directory; existing requests remain compatible.
- A direct-pour formula operand that names no existing file or registry formula and is not a valid formula name (for example `..`, `-x`, `a/b`) reports `BEADS_GRAPH_ID_INVALID` instead of `BEADS_DIRECT_SOURCE_FAILED`; exit status is unchanged.
- Layered sc-compose configuration supplies read roots and optional path overrides to the CLI and Python bindings.

### Changed

- Plain dry-run and scaffold warnings, workspace recommendations and configuration warnings print the code, location, `caused by:` and `recovery:` lines their `--json` carries. Beads errors print every cause and hint. Codes, exit status and `--json` output are unchanged.
- Plain error text prints each cause on its own `caused by:` line, the include chain for every error that carries one, and the allowed roots before the `recovery:` lines. Codes, exit status and `--json` output are unchanged.
- A render error's `cause` no longer repeats its message and engine location; `details.location` adds `site`, the `file:line` that plain output prints (null when unknown). `sc_composer::is_render_engine_cause` is removed (never released).
- `validate` and `lint` print the `caused by:` and `recovery:` lines that their `--json` diagnostics carry. Codes, exit status and `--json` output are unchanged.
- `yaml_serde` and `libyaml-rs` are removed from the dependency tree; every YAML read uses the one `sc-composer` decoder (`saphyr-parser`).
- `sc-composer` removes the public `input_value_from_yaml` helper and shares its YAML decoder across variable files, frontmatter, and extraction. Frontmatter syntax-error columns are 1-based.
- `sc_composer_beads::BeadDiagnostic::graph_id_invalid` is removed; use the standard error API.
- Every public Beads-wheel function returns `ScError` with `ERR_ARGUMENT` and `details.argument` (`name`, `expected`, `given`) for a wrong-typed argument; missing, surplus, and unknown arguments remain `TypeError`.
- `validate --lint --json` reports `payload.valid: false` when lint reports an error; v1.9.0 reported `true` while exiting 2.
- On Windows, messages for a template path not found or outside configured roots omit the verbatim `\\?\` prefix; `details.path` and `details.attempted_paths` are unchanged.
- Breaking: Beads errors use the `sc-error/1` document; receipt diagnostics retain their legacy fields and add the complete document. The Beads Python wheel returns `ScError` instead of raising `BeadComposeError`; construct requests with `BeadComposeRequest.create`. `BeadComposeError` is no longer raisable or picklable.
- Breaking: the sc-compose Python wheel returns `ScError` instead of raising. `ScComposeError`, `ScRenderError`, `ScValidationError`, `ScResolveError`, `ScIncludeError`, `ScConfigError`, and the `recovery_hints`, `diagnostic_kind`, `diagnostic_message`, and `diagnostic_occurrence` attributes are removed. Every fallible wheel function and method returns `T | ScError`; the eight constructors (`VariableName`, `ProfileName`, `ConfiningRoot`, `ComposePolicy`, `PassConfig`, `ComposeRequest`, `NamedTemplateAsset`, `LoadedTemplateRequest`) are `.create(...)` and `Class(...)` raises `TypeError`. `ScError` adds `code`, `class_name`, `severity`, `message`, `details`, `hints`, `cause`, and `to_json()`. The `sc-compose-py.python.overlay.json` catalog overlay is removed.
- `sc-error::CodeRow` requires `details` for static structured fields; Beads adds `BeadStage::{Request, Receipt, Output}`.
- The Beads Python stage now reflects the actual graph operation instead of the former `request` fallback for `BEADS_GRAPH_PARENT_NOT_FOUND`, `BEADS_GRAPH_SCOPE_MISMATCH`, `BEADS_GRAPH_FORMULA_UNSUPPORTED`, `BEADS_GRAPH_RELATION_INVALID`, `BEADS_GRAPH_CONFLICT`, `BEADS_GRAPH_EDGE_CONFLICT`, `BEADS_GRAPH_EDGE_MISSING`, `BEADS_GRAPH_READ_FAILED`, `BEADS_GRAPH_APPLY_FAILED`, and `BEADS_GRAPH_APPLY_UNCONFIRMED`.
- Python wrong-type arguments now reach one Rust conversion and report `ERR_ARGUMENT` with a parameter contract; missing arguments, surplus positional arguments, and unknown keywords remain Python call-signature `TypeError`s. Optional typed parameters also accept explicit `None` to select their documented default. Argument-reading interrupts and out-of-memory errors remain exceptional.
- Name and root constructors return shared coded errors; `InvalidVariableNameError` and `InvalidProfileNameError` are removed. Named variable conversion retains the caller’s argument name. Configured root labels and skipped-root reasons travel as error details; root serialization remains a plain canonical path. Template-path refusals retain configuration I/O errors as complete nested causes. Unavailable example/template stores use the same library refusal in the CLI and wheel as `ERR_ARGUMENT`. Examples now report that the executable directory could not be determined (previously `ERR_INTERNAL`), retaining exit 3; templates report the unavailable platform user-data directory. Each refusal names its own configuration environment variable.
- Breaking library changes: `write_composed` returns `sc_error::Error`; `OutputCheckError::into_error` preserves the full rejection document. `WriteError`, `InvalidInputValueError`, the no-op Rust `validate_input_value`, and `DiagnosticEnvelope::attach_error_details` are removed. Python `validate_input_value` remains available.
- CLI JSON failures now carry the complete `sc-error/1` document in `diagnostics[0]`, including structured details and recursive typed causes; warning and lint-finding documents retain their existing shape. Usage failures report `ERR_USAGE` (exit 3), and `--json` after `--` is treated as an operand. Help and version remain plain text with exit 0. Caught panics report `ERR_INTERNAL` and exit 2.
- Standard failure codes replace `ERR_VAL_ARGUMENT`, `ERR_CONFIG_MODE`, `ERR_EXTRACT_INVALID_REQUEST`, and the unused `ERR_VAL_NESTED_ARRAY_UNSUPPORTED`. File access failures use `ERR_IO`; malformed file contents retain `ERR_CONFIG_PARSE` with a path. Non-UTF-8 include content retains `ERR_CONFIG_READ` and exit 2. Missing template-edit targets report `ERR_RESOLVE_NOT_FOUND`. Invalid extraction requests now exit 3 rather than 2.
- Consumers pinned to CLI 1.9.0, including atm-core, must migrate failure-document readers and renamed codes together before updating the pin. atm-bd and every wheel consumer that catches `ScConfigError` must check for a returned `ScError` instead. Existing missing-variable primary messages are preserved; human recovery lines now print the same occurrence and catalog hints as the JSON document, once each.
- Breaking: `sc-error::Error::code()` now returns `Code`; `Error::uncoded`, `Error::hint`, and `ErrorFields::{hint,sources}` are removed. Read occurrence hints, structured details, and recursive typed causes through `fields()`. Typed payloads attached by `with_detail` implement `Detail`.
- `sc-error` adds neutral standard codes (`ERR_INTERNAL`, `ERR_ARGUMENT`, `ERR_IO`, `ERR_USAGE`), path-carrying `Error::io`, and the dependency-free `sc-error/1` JSON document, schema, and reusable conformance reference. Structured maps preserve runtime keys and signed, unsigned, and finite floating-point numbers.
- JSON envelope keys now follow declaration order.

- Plain error text prints `details.path` and every `details.attempted_paths` entry, and template-init prints the allowed roots carried by an error. `extract` and `verify` print their warnings with recovery lines.

- Removed ConfigError, IncludeError, ResolveError, ValidationError, RenderError, ExtractError; replacement: `sc_composer::ComposeError` (= `sc_error::Error`); construct with `codes::err_*`.
- Removed ComposeError variants (Config/Include/Resolve/Validation/Render/Extract); replacement: `Error::class()` against `codes::CONFIG` etc.
- Removed DiagnosticCode, ALL_CODES, CODE_ROWS, `DiagnosticCode::as_str/class/ALL`; replacement: `sc_error::Code` (`code.wire()`, `code.class()`), `codes::ALL`.
- Removed ErrorClass; replacement: `sc_error::Class` (`codes::RESOLVE` ..).
- Removed fill (doc-hidden); replacement: `sc_error::fill` (never panics; `<missing:name>`).
- Removed accessors `.location() .column() .include_chain() .recovery_hints() .diagnostics() .attempted_paths() .backtrace()`; replacement: `error_location .. diagnostics` free functions; `attempted_paths` read via `Error::detail::<AttemptedPaths>()`; `backtrace` removed.
- Removed `RenderError` Display "template rendering failed"; replacement: Display is the row message (behaviour change, not contract).
- Beads `BeadComposeError` variants are replaced by the `sc_error::Error` alias and typed details.
- Beads `BeadErrorClass` is replaced by `Error::class()` and `codes::{REQUEST, EXECUTION, ADAPTER}`.
- Beads `*_CODE` constants and `GRAPH_CODES` move to `codes::*`.
- Beads `BeadComposeError::code()` is replaced by `error_code` or `Error::code()`.
- Beads `BeadComposeError::stage()` is replaced by `error_stage`.
- Beads `BeadComposeError::cleanup_warning()` is replaced by the `cleanup_warning` free function.
- Beads `CleanupFailed::source()` no longer wraps the primary error; the primary error is returned with cleanup details and a warning.
- Beads I/O sources are shared through `Arc`; downcast the source to `std::io::Error`.
- On Windows, Beads now displays verbatim paths with a lowercase drive letter in uppercase, matching sc-compose.


- Extraction errors display their message without the diagnostic code or source; use `code()` for the code and `Error::source()` for the cause.
- Removed Rust `Renderer::with_delimiters_and_json_escape_mode`; use `Renderer::with_delimiters` with `TemplateEscapeMode`.
- Removed Rust `Renderer::with_delimiters_and_escape_mode`; use `Renderer::with_delimiters` with `TemplateEscapeMode`.
- Removed Rust `discover_tokens_with_delimiters`; there is no public replacement.
- Rust `Diagnostic` now exposes public `cause` and `hints` fields.
- Rust `InitResult` adds the public `created` field; external struct literals must specify it. Previously serialized results deserialize with an empty list.
- Report errors retain typed filesystem, glob and parser causes in their error chains; diagnostic codes are unchanged.
- Lint no longer treats malformed raw openers with repeated control markers or nonbreaking whitespace as raw blocks, matching the renderer.
- `sc_composer::template_scanner` exposes `next_foldable_expression` and `FoldableExpressionSpan` for scanning ordinary expression delimiters.
- Rust `Renderer::with_delimiters` accepts the explicit `TemplateEscapeMode`.
- Report catalogs accept the bundled `public_api`, `cli`, and `icd` template families as report kinds.
- Removed the unused Rust `RecoveryHintKind::ProvideVariable` variant.
- Removed the unused Rust `ResolverPolicy::ambiguous_without_runtime_is_error` field.
- Removed the unused Rust `MetadataValue::to_json_value` and `ConfiningRoot::into_inner` methods.
- Removed the unused Rust `ParsedTemplate::from_parts_validated` constructor.
- `sc-composer-beads` removes the unused `execute_bead_request*` and `execute_graph_revision_with_runner` Rust wrapper APIs; use `execute(ExecuteInput)` instead.
- Report index and verification reject sibling-report artifacts outside `reports/latest/<id>` with `ERR_CONFIG_PARSE` (exit 3), using the same artifact rule as publish-manifest.
- Report family lookup rejects malformed `[[report]]` data with `ERR_CONFIG_PARSE` instead of ignoring it.
- The minimum supported Rust version is now 1.98.1 (previously 1.94.1).
- Unknown top-level keys in the first frontmatter block now emit `WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY`; put custom data under `metadata`.
- Templates can call `raise_exception(message)` to stop rendering with `ERR_RENDER_RAISED`.
- `lint` and `lint --json` use the template analyzer or repository sweep and its diagnostic envelope instead of the former sc-lint runner output.
- A present but malformed `reporting.templates` entry in `reports/catalog/reports.toml` is now an `ERR_CONFIG_PARSE` error instead of silently using the bundled template.
- Reports smoke creates its output directory when missing.
- The render-many source-set identifier is accepted and ignored by the CLI and Python wheel.
- Reports publish-manifest now fails with `ERR_CONFIG_PARSE` when the archive root cannot be read, instead of writing `archive_root: null`.
- Reverse extraction uses one evidence-ratio confidence rule across formats and returns `ERR_EXTRACT_<FMT>_SHAPE_MISMATCH` when a string placeholder renders as a typed value in JSON, TOML, or YAML; raw static-text mismatches use `ERR_EXTRACT_RAW_STATIC_MISMATCH`; and adjacent placeholders use `ERR_EXTRACT_AMBIGUOUS` across formats, reserving format-specific ambiguity codes for repeated paths. CLI extraction errors preserve their native error and parser cause.
- Extraction `--json` errors include an optional cause chain and recovery hints.
- Beads subprocess spawn failures report `BEADS_BD_UNAVAILABLE`; output-capture or wait failures after spawn report `BEADS_BD_CAPTURE_FAILED` with the cause, retaining an uncertain write outcome when process completion cannot be captured.
- `template-init` resolves relative paths against the current directory and, like `frontmatter-init`, confines the edited target to its containing directory; a target escaping through a symlink is refused with `ERR_RESOLVE_ESCAPE`.
- `RenderCheckMeta::for_request` (public since 1.8.0) returns `Result<RenderCheckMeta, sc_composer::ComposeError>` and reports unreadable JSON template metadata as `ERR_IO` with its native cause. `RenderCheckMeta::for_template_with_format` is unchanged.
- On Windows, include-escape diagnostics display a round-trip-checked canonical path for entry templates and absolute or verbatim includes; diagnostic codes and exit behavior are unchanged.
- CLI pass inputs return exit 3 with `ERR_USAGE` for global `--var`/`--var-file` inputs before `--pass` without `--all`, pass groups without `--all`, and global inputs mixed with `--all`. Use pass-scoped inputs with `--all`.
- Custom expression delimiters now share standard composition semantics: `TEMPLATE_NAME` contains the filename rather than the absolute path, defaults from included templates apply to rendering, and `variable_sources` includes builtins and included defaults exactly as standard rendering does.
- YAML extraction reports nested depth violations as `ERR_EXTRACT_INPUT_LIMIT` and nested duplicate keys as `ERR_EXTRACT_YAML_DUPLICATE_KEY`, replacing parser-dependent `ERR_EXTRACT_TEMPLATE_UNSUPPORTED` or `ERR_EXTRACT_YAML_MALFORMED` fallbacks.
- Report output write, copy, and directory-creation failures now return `ERR_RENDER_WRITE` (CLI exit 2; Python returns `ScError`) instead of `ERR_CONFIG_PARSE` (exit 3).
- The Rust Beads direct-pour input now requires a formula operand rather than accepting an absent one.
- Beads template-path normalization errors retain the underlying filesystem error.
- Variable collection decodes process environment entries only when an environment prefix is configured.
- Direct Beads formula discovery reports a failed `bd where` command with code `BEADS_WHERE_FAILED`; failed `bd formula list` commands retain their underlying cause.
- The Beads Python `pour_formula` entry point now uses its native keyword signature.
- Beads wheel staging cleanup warnings are emitted as Python warnings.

### Fixed

- Checked-output depth failures preserve their exact diagnostic message through conversion and expose the typed line, column, and byte offset.
- JSON and TOML extraction reports `ERR_EXTRACT_TEMPLATE_UNSUPPORTED` for a template syntax error outside every placeholder; `ERR_EXTRACT_*_VALUE_UNSUPPORTED` is reported only when the parser stops inside a placeholder.

- `BeadComposeReceipt.from_json` returns `ScError` for a wrong-typed argument; deeply nested compose variables no longer crash Python, and `bead_variables` refuses lists of pairs.

- A huge brace count no longer aborts Python discovery; `to_forward_slash` refuses an undecodable path.

- Beads render failures name the template file and line.

- Frontmatter errors report file lines, var-file syntax errors retain parser reasons, and JSON var-file errors after escaped emoji identify the real problem.

- Errors in adjacent or nested conditional includes name the right file and line; `details.location.line_text` is source text; frontmatter errors in an included file carry the include chain.

- Core YAML tags in verbatim form are honoured; frontmatter and report source metadata accept null and complex nested keys.

- Beads diagnostics retain the complete error document without panicking when deeply nested details exceed the JSON parser depth limit.

- `frontmatter-init` on a valid file succeeds when it is given as a relative path. v1.9.0 failed a bare relative filename such as `ok.md` with `ERR_CONFIG_PARSE` (`failed to canonicalize root`), and a relative path with a directory component such as `fm2/ok.md` with `ERR_RESOLVE_NOT_FOUND`.
- Template-edit content read failures and workspace template-directory scan failures now report `ERR_IO` instead of `ERR_CONFIG_PARSE`; malformed input still reports `ERR_CONFIG_PARSE`.
- Beads request validation checks all variable names before values, restoring the v1.9.0 error precedence when both are invalid.
- Windows Beads allowed-root path errors omit the verbatim path prefix.
- Human-readable Beads diagnostics use display names for error kinds and stages.
- Beads graph creation failures report a named failed operation when no command was recorded.
- Direct Beads formula discovery limits failure-cause text to the shared short diagnostic.
- Beads subprocesses receive closed standard input rather than inheriting the caller's input, so they cannot wait for an interactive response.
- Directive inspection recognizes directives after an `endraw` inside a literal `{# #}` in a raw block, matching the renderer.
- Beads render failures retain their underlying error source.
- Report error messages no longer repeat their causes; causes remain available through error sources and the `cause` field.

- Commands report `ERR_RENDER_WRITE` and exit 2 on a broken stdout pipe (v1.9.0 could panic with exit 101; `extract --json` exited 3).

- Lint findings template paths no longer show the Windows verbatim prefix.

- Pass-2+ render diagnostics now carry the template path.
- `templates add` and `add_template` reject non-regular files during import instead of blocking while copying them.

- An invalid later configured root replaces the earlier root of the same name instead of leaving it active. On Windows, `SC_COMPOSE__` environment names are matched case-insensitively; explicit Python wheel store paths take precedence over inherited environment aliases.
- Write failures no longer suggest append mode; they retain the applicable catalog recovery hint.

### Behavior changes

- YAML integers of 2^128 and above and frontmatter defaults outside the i64 and u64 ranges are refused; v1.9.0 rounded them to floats.
- Normal terminal execution now writes command logs and INFO lines to stderr for `help` and `bead render`, like other commands.
- Multi-pass `template-init` indents list items by two spaces and may quote with double quotes; the YAML has the same meaning.
- The reference model lists `--json` as a global option.

- Beads requests refuse integers outside the i64 and u64 ranges instead of rounding them.

- A lone `-` as a YAML flow-collection entry (`[-]`, `{a: -}`) in a `--var-file` is invalid YAML 1.2 and now fails with `ERR_CONFIG_PARSE` (a configuration-class code, exit 3 from `render --var-file`). v1.9.0 and earlier accepted it. Frontmatter also rejects it with `ERR_CONFIG_PARSE` (exit 3); YAML extraction rejects a template containing it with `ERR_EXTRACT_TEMPLATE_UNSUPPORTED` (exit 2).

### Error code changes

Codes are contract. Each row is a failure whose code changed from v1.9.0 (the old code was wrong for that failure).

| Command or call | Old code | New code |
|---|---|---|
| `sc-compose bead render` with an invalid `ref` | `BEADS_REQUEST_DESERIALIZATION_FAILED` | `BEADS_GRAPH_ID_INVALID` |
| `sc-compose reports verify` and `reports publish-manifest` with missing required evidence | `ERR_CONFIG_PARSE` | `ERR_IO` |
| `sc-compose templates add <missing source>` | `ERR_CONFIG_PARSE` | `ERR_IO` |
| `sc-compose frontmatter-init --file <missing file>` with a bare relative filename such as `nofile.md` | `ERR_CONFIG_PARSE` | `ERR_RESOLVE_NOT_FOUND` |
| `sc-compose frontmatter-init --file <missing parent directory>` | `ERR_CONFIG_PARSE` | `ERR_IO` |
| `sc-compose frontmatter-init --file <directory>` | `ERR_CONFIG_PARSE` | `ERR_IO` |
| `sc-compose frontmatter-init --file <file that already has frontmatter>` with a bare relative filename such as `has.md` (an absolute path is unchanged) | `ERR_CONFIG_PARSE` | `ERR_CONFIG_READONLY` |
| `sc-compose frontmatter-init --file <file that already has frontmatter>` with a relative path that has a directory component, such as `fm/has.md` | `ERR_RESOLVE_NOT_FOUND` | `ERR_CONFIG_READONLY` |
| `sc-compose template-init <directory> --pass 1 --var x=y` | `ERR_CONFIG_PARSE` | `ERR_IO` |
| `sc-compose init --root <root with an unreadable subdirectory>` | `ERR_CONFIG_PARSE` | `ERR_IO` |
| `sc-compose render --var-file <YAML integer above u64::MAX>` | `ERR_CONFIG_PARSE` | `ERR_CONFIG_VARFILE` |
| `sc-compose render --var-file <YAML integer below i64::MIN>` | `ERR_CONFIG_PARSE` | `ERR_CONFIG_VARFILE` |
| `sc-compose render --var-file <nesting deeper than 128>` | `ERR_CONFIG_PARSE` | `ERR_CONFIG_VARFILE` |
| `sc-compose render --var-file <top-level non-string key, such as 1: x>` | `ERR_CONFIG_VARFILE` | `ERR_VAL_OBJECT_SHAPE` (configuration class, exit 3) |
| `sc-compose render --var-file` with `v: [-]` | none (exit 0) | `ERR_CONFIG_PARSE` |

### Removed

- Removed the unused Rust `OutputCheckReason::{ContractViolation, RenderFailure}` variants, introduced in v1.4.1.

- `sc-composer-beads` removes `BeadComposeError::{DIRECT_REQUEST_INVALID_CODE, DIRECT_STAGING_FAILED_CODE, DIRECT_SOURCE_FAILED_CODE, DIRECT_SNAPSHOT_FAILED_CODE}` (v1.9.0) and `BD_CAPTURE_FAILED_CODE`; use `BeadComposeError::code()`.

- The `execute_bead_request_with_options_and_diagnostics`, `execute_graph_revision`, `execute_graph_revision_with_options`, and `execute_graph_revision_with_options_and_runner` Rust Beads entry points introduced in v1.9.0 are removed; use the retained execution APIs.
- `sc-compose lint --target` (sc-lint runner, public since v1.9.0) is removed; run the installed `sc-lint` tool directly (Rand, 2026-12-13).
- The `sc-composer-beads` `BeadGraph::new` and `GraphApplyPartial::new` constructors, public in v1.9.0, are removed.
- `sc-composer-beads` removes the public `BeadComposeError::{PreviewPourFailed, PourFailed}` variants and `render::render_formula`, all introduced in v1.9.0; use stage outcomes and `execute()` for rendering.

- sc-composer no longer exports Delimiters, discover_tokens_with, validate_with_observer_and_delimiters, JSON_LEGACY_WARNING, ObservationEvent or ObservationSink; none had a caller in the CLI, the wheels or atm-core.

- sc-composer-beads no longer exports GraphChanges, a detail that nothing read (the same changes stay in the --json details); `error::graph_plan_changed` now takes `&[GraphChange]` instead of `Vec<GraphChange>`.

## [1.9.0] - 2026-11-16

### Added

- `sc-compose bead repour FORMULA --root <bead-id>` updates an already poured
  or attached plan in place (an attach by request file with `parent` and `ref`). Plan-owned fields are updated, missing nodes and edges are
  created, and ids and runtime state (status, notes, assignee, close state)
  are kept. Obsolete internal edges are removed; external edges are retained
  and reported. Removed nodes retain their runtime state, receive the
  `repour:removed` label, and are reported with a separate remove command. `pour` and `attach` no longer refuse a run that mixes
  new and existing beads; the retired refusal code is
  `BEADS_GRAPH_ATOMIC_UPDATE_UNAVAILABLE`. Receipt actions add `update`,
  `updated`, and `retained`.

- CLI and Python provide dry-run previews and structured revision changes. A
  changed existing target refuses `pour` and `preview-pour` with a conflict
  recommending `repour`. Repour refuses dirty or unknown database state by
  default; `--allow-uncommitted` (Python `allow_uncommitted=True`) overrides
  it. Partial failures report applied and pending work. Run `sc-compose help
  repour` and `sc-compose help repour-strategy` for guidance.

- Example pack `evidence-report` (`.xhtml.j2`) renders well-formed XHTML;
  a test parses the rendered output as XML (#1045).

### Changed

- Templates with frontmatter now use argument-only variable discovery even
  without `--strict`: Jinja tag names and filter targets no longer count as
  variables, and comments and literal raw-block bodies are skipped (#1043).
  Passing an undeclared input such as `autoescape` now produces an unknown/
  extra-input diagnostic under the configured unknown-variable policy.
  Templates without frontmatter retain their v1.7.0 default scan; strict
  diagnostics and the public `ComposePolicy` structure are unchanged.

- Bare `sc-compose examples` lists packs successfully. Listings advertise
  required variables or sample var-files, and unknown packs suggest close
  names or matching template formats (#1044).

- Document release binaries as the preferred pinned install and clarify
  the limits of source installs with Cargo (#1041).
- Workspace crate dependencies (`sc-sha`, `sc-composer`, `sc-composer-beads`)
  now require the exact matching version, preventing resolution to a newer
  sibling release (#1041).
  The prerelease tag tool preserves these exact `=` requirements when it
  bumps workspace versions (#1041).

- Release candidates build and smoke-test the three Python packages on the six
  wheel platforms with CPython 3.9 and 3.11–3.15; Windows ARM64 starts at
  3.11. Publishing requires a passing check for the candidate commit
  (#1134, #819).
- Rust Beads revision APIs now use non-exhaustive enums and receipt/options
  structs. Use `GraphRevisionOptions::new`, `GraphApplyPartial::new` and
  `BeadGraph::new` instead of struct literals, and include wildcard match arms
  for operation, stage, outcome and revision enums. `GraphChange::FieldChange`
  uses `GraphField` with `as_str()` / `as_flag()`; its JSON field names stay the
  same. Partial-apply details add `cause_code` and `outcome_uncertain`, and
  unknown database-state errors retain `cause_code`. Partial-error details are
  boxed to keep the error type small. These source changes are
  included without a major version bump because the Beads API has no users.

### Fixed

- Repour rejects a blocking dependency cycle in the resulting graph before
  applying changes.

- Homebrew installs the bundled examples under `pkgshare/examples`, where
  pack discovery looks, so `sc-compose examples list` finds them after
  `brew install` (#1039). Release CI now runs `examples list` against each
  staged release archive. The README records which install channels ship the
  examples; winget is not yet verified on Windows.

- The real-bd qualification runner (`scripts/test_real_bd.py`) builds test
  binaries first and runs each ignored test in its own process group with a
  hang guard, instead of one wall-clock limit for the whole suite.

### Known limitations

- Server-mode dirty/clean detection, real partial failure, and real graph
  cycles are deferred to the post-Phase W integration-test suite.

- Winget installs are not yet verified to keep the bundled examples next to
  the executable (#1039); this is checked after the 1.9.0 publish.

## [1.8.0] - 2026-11-06

### Added

- `sc-compose bead --render-by <sc-compose|bd>` selects the formula renderer
  on every `bead` subcommand. The Rust crate and Python package offer the same
  selection: Python `render_by=` keyword, Rust `BeadRenderBy` with the
  `execute_bead_request_with_options*` functions. The existing request layouts
  are unchanged.
  - The default, `sc-compose`, renders both `{{ name }}` and `{{{ name }}}`
    once; caller values that contain delimiters stay data.
  - `--render-by bd` keeps the 1.7.0 behaviour: triple braces are sc-compose
    expressions, and double braces are left for bd.
- `sc-compose bead pour FORMULA [--var KEY=VALUE ...]`: a direct pour form that
  takes a formula path or registry name. The command supplies
  `CreatePersistentBeads` itself. The JSON request form still requires
  `pour_authorization` explicitly.
- `--strict` (Python `strict=`) turns on undeclared-variable validation for
  templates that declare a schema. It is off by default. Templates without
  frontmatter or a schema render as in 1.7.0, and there is no strict-only
  default (#783).
- Advanced-renderer graph beads record stable provenance, which ownership
  checks use on re-runs.
- `sc-sha-go` declares six native target coordinates and canonical release
  staging. The windows/amd64 and windows/arm64 GNU cross-checks run through
  `cargo xwin` as a compile-time check only, not an MSVC validation.
- Python wheels are declared for six runner coordinates for each of
  `sc-compose`, `sc-composer-beads` and `sc-sha`. The wheels are abi3-py39
  with `requires-python >=3.9`; Windows ARM64 requires 3.11+.
- `sc-compose reference [--json]` exports the live CLI reference model.
  Routine CI checks that the generated CLI reference is up to date.

### Known limitations

- **Mixed graph updates are refused.** With the default renderer, `pour` and
  `attach` refuse a run that would combine planned additions with
  already-existing operation-owned beads, or add edges to an otherwise
  unchanged graph. The refusal is `BEADS_GRAPH_ATOMIC_UPDATE_UNAVAILABLE`, and
  it happens before any write, because no atomic bd update with ownership
  preconditions is qualified. Fresh creates and exact replays are unaffected.
  Automatic declared-edge additions between existing beads are therefore not
  delivered in this candidate.
- sc-compose does not serialize concurrent pours or attaches. Under a race, bd
  decides the committed state.
- Full-platform qualification (30 cells) is pending the single V7 run. Go
  linking and running on the six coordinates is a manual preflight step.

### Fixed

- ADR-0026 review fixes: template-root escapes are reported distinctly from
  other resolution errors; duplicate-key detection has a single visitor owner;
  rendering diagnostics keep custom delimiters; include line-ending layout and
  source lines after conditional includes are preserved; a valid profile match
  is retained when other candidates are invalid; containment holds across
  Windows root aliases and reentry through existing paths is refused.
- Python `ScRenderError` for a template syntax error carries
  `ERR_RENDER_TEMPLATE`.
- Bead identifiers that contain control characters are refused with
  `BEADS_GRAPH_ID_INVALID`. This covers constructors, the request `parent`,
  and `bead:` relation endpoints.
- Python wheel render entry points now reject malformed JSON output in line
  with the CLI (#787). Callers that previously received malformed JSON from
  `compose`, `compose_file`, or `render_loaded_template` now receive
  `ScRenderError` with code `ERR_RENDER_JSON_MALFORMED`.

### Changed

- Release tooling: the repository opts into the sc-publish GitHub prerelease
  path through `release/sc-publish-install.json` (`[prerelease]` in the
  rendered `release/publish-artifacts.toml`), with the consumer-owned
  `scripts/prerelease_tag.py`. A prerelease uses the workspace version only if
  `prerelease/vX.Y.Z`, `vX.Y.Z` and the registries have never carried it;
  otherwise only the patch number is incremented, and a patch bump is committed
  to the non-protected branch it was run from. Minor and major numbers are never
  changed, so 1.8.0 can never become 1.9.0 this way. Its `--dry-run` is
  local-only and mutates nothing. No prerelease or release tag has been created.
- The real Beads integration tests (`graph_bd`, `bd_integration`, and the CLI
  `bead` tests) are `#[ignore]` and run explicitly by
  `scripts/test_real_bd.py`, which fails on zero executed tests, in CI.
- The existing Rust `execute_bead_request` entrypoint now defaults to
  `BeadRenderBy::ScCompose` instead of v1.7.0's bd-owned rendering. To retain
  the v1.7.0 behavior, use an existing `execute_bead_request_with_options*`
  entrypoint with `BeadExecutionOptions { render_by: BeadRenderBy::Bd,
  strict: false }`. Request layouts remain unchanged.
- Replaced archived `serde_yaml` 0.9 (RUSTSEC-2024-0449) with the maintained
  `yaml_serde` 0.10.7 fork under the same `serde_yaml` alias. Parsed values,
  errors, and re-serialization were verified identical on a 2,056-case
  differential corpus. The parser, `libyaml-rs`, is a maintained C-to-Rust
  libyaml port and still contains unsafe code.
- `sc-sha-go` Rust scaffolding is generated by the pinned `uniffi-bindgen`
  0.31.2 CLI and committed, with a CI drift check. Removing `uniffi_build`
  clears RUSTSEC-2026-0374 from the active dependency graph.
- Removed the unused `sc-compose-test-support` workspace dependency alias;
  `sc-composer-beads` tests no longer depend on it.
- `verify`: upgraded `similar` from 2.7.0 to 3.2.1. The unified diff shown
  on a drift mismatch may be laid out differently on repetitive input (about
  30% of repetitive test inputs; unchanged for ordinary template edits). The
  match/mismatch decision is unchanged.
- Upgraded `ulid` from 1.2.1 to 3.0.0; output path IDs retain the 26-character
  Crockford format.
- Upgraded `sha2` from 0.10 to 0.11; hashes remain byte-identical and the
  compatibility vectors are unchanged.
- Upgraded the Python bindings from PyO3 0.29 to 0.30 without an API change.
- Upgraded UniFFI scaffolding to 0.31.2 while retaining
  `uniffi-bindgen-go v0.7.1+v0.31.0` (ADR-0020).
- Pinned MiniJinja to 2.18.0 to preserve template boolean rendering; upgraded
  `process-wrap` to 10.0.1.
- Updated CI Actions and semver-compatible dependencies in the lockfile.

## [1.7.0] - 2026-10-08

### Added

- `sc-compose bead attach` and `preview-attach`: attach the steps of a rendered
  Beads formula under an existing bead with one `bd create --graph`
  transaction. Requires `parent`, `ref` and `pour_authorization`
  (`CreatePersistentBeads`). In this release existing beads are not edited; a re-run
  classifies each planned bead and edge as created or existing, and missing
  edges are reported with `bd dep add` recovery commands. Relations between
  steps and existing beads are supported. Receipts carry `pour_mode`, `graph`
  and `missing_edges`. See ADR-0023 and the `bead` manual.
- By-path graph `pour` and `preview-pour`: when the rendered formula is outside
  the active Beads registry, the pour is planned and applied as a graph instead
  of requiring a copy in `formulas/`. Registry pour is unchanged.
- `sc-compose render --append <file>`: appends the rendered JSON object as one
  compact line to a JSON-lines file, refusing non-objects and files without a
  final newline, and rolling back a failed write. A failed rollback names the
  target and carries an inspect-path recovery hint, in the `--json` envelope as
  `diagnostics[].path`.
- The `sc-composer-beads` Python adapter exposes attach and graph pour,
  including `missing_edges` on receipts.
- GitHub Releases now attach the per-target `sc-sha-go` Go module bundles
  (`sc-sha-go-<rust-target>.zip` for Linux/amd64, macOS/arm64 and
  Windows/amd64). Earlier releases documented these assets but never attached
  them. Install steps are in `docs/integrations/sc-sha-go.md`.
- The CLI moves to the `sc-observability` v2 logger; the observability
  contract (FR-9 to FR-11) is unchanged.
- New error codes are registered in `docs/error-code-registry.md`: every
  `BEADS_*` code and `ERR_RENDER_JSON_DEPTH_LIMIT`,
  `ERR_RENDER_JSON_MALFORMED` and other previously unlisted `ERR_*` codes.

### Library API changes (`sc-composer-beads`)

No major version bump: the crate has no external users yet.

- `BeadComposeRequest.formula_name` is now `Option<FormulaName>` (required only
  for registry `pour` and `preview-pour`). Only attach operations require the
  portable name grammar. `FormulaName::for_operation` applies the same rule as
  the JSON parser.
- New public request fields `parent`, `ref_` and `relations`; new receipt
  fields `pour_mode`, `graph` and `missing_edges`.
- New enums and variants: `BeadOperation::{PreviewAttach, Attach}`,
  `BeadPourMode`, the graph node and edge action types, and `BeadErrorClass`.
- 13 new `BeadComposeError` variants: `RequestReadFailed`,
  `RelationEndpointInvalid` and the eleven graph variants
  (`GraphParentNotFound`, `GraphIdInvalid`, `GraphScopeMismatch`,
  `GraphFormulaUnsupported`, `GraphRelationInvalid`, `GraphConflict`,
  `GraphEdgeConflict`, `GraphEdgeMissing`, `GraphReadFailed`,
  `GraphApplyFailed`, `GraphApplyUnconfirmed`). The enum is
  `#[non_exhaustive]`.
- `parse_request_for_operation` lets an adapter parse a request under the
  subcommand's operation, which decides `formula_name` tolerance and how an
  invalid id is classified.
- Request JSON errors report the line and column of the request file.
- Failed registry receipts after mode selection keep `pour_mode`; cook and
  other diagnostics name the public formula path, never the private
  `.sc-compose-input-*` snapshot; `shell_quote` recovery commands are POSIX
  `sh` words.

### Changed

- Bumped the Rust workspace (`sc-sha`, `sc-composer`, `sc-composer-beads`,
  `sc-compose`) and the Python distributions (`sc-sha`, `sc-compose`,
  `sc-composer-beads`) to `1.7.0`.
- README: new "Beads Workflows from Templates" section, `bead` commands and
  `--append` in the CLI reference, and `sc-composer-beads` install rows.
- `sc-composer-beads`: a `bd create --graph` that exits 0 but whose response
  cannot be consumed is now `BeadComposeError::GraphApplyUnconfirmed`
  (`BEADS_GRAPH_APPLY_UNCONFIRMED`) instead of `GraphApplyFailed`, because
  beads may already exist; its recovery is to reconcile before pouring again.
  Exhaustive matches on `BeadComposeError` must add the new variant.
- `sc-composer-beads`: `BeadComposeError` is now `#[non_exhaustive]`; match
  it with a wildcard arm. Adapters classify errors through the new
  `BeadComposeError::stage()` and `BeadComposeError::class()`
  (`BeadErrorClass::{Request, Execution}`, mapped by the CLI to exit 3 and 2),
  and take codes from the new `BeadComposeError::*_CODE` constants and
  `BeadComposeError::GRAPH_CODES`. `PourAuthorization::as_str()` returns the
  wire token. The Python `BeadComposeRequest.pour_authorization` getter now
  returns the stored token. No major version bump: the crate has no external
  users yet.

### Fixed

- Bead rendering (`sc-composer-beads` and `sc-compose bead`, every
  operation) now refuses a `{{{ variable }}}` that has no caller value and no
  frontmatter default with `BEADS_RENDER_FAILED` naming the variable, and
  writes nothing. It previously rendered as `""` in TOML and `"null"` in JSON
  formulas. Core `sc-compose render` semantics are unchanged.
- `sc-composer`: new opt-in `Renderer::refusing_undefined()` fails a render
  that prints an undefined value with `ErrValUnboundVariable` naming the
  expression; `if`/`is defined` tests, loop locals and globals such as
  `range` are unaffected. Bead rendering uses it. The default renderer stays
  lenient.
- `sc-compose bead` (every operation, including the 1.6 `render`, `validate`,
  `preview-pour` and `pour`):
  - Template frontmatter is honored: declared `required` variables are
    enforced and `default` values apply.
  - `@` includes in formula templates expand, confined to
    `working_directory`.
  - Relative `template` and `rendered_formula` paths resolve against
    `working_directory`, not the process's current directory.
  - An unusable `rendered_formula` path (missing parent directory, no file
    name) is reported as the new `BEADS_OUTPUT_PATH_INVALID`, naming the
    field and rule, instead of `BEADS_TEMPLATE_PATH_INVALID`.
  - A failed `bd cook` keeps `bd`'s cause in the receipt and `--json`
    diagnostics instead of a bare exit status.
  - Non-UTF-8 request paths are reported in diagnostics instead of failing to
    serialize.
  - Windows: rendered output replaces an existing file without deleting it
    first, retrying briefly on sharing violations; UNC roots are preserved
    and diagnostics show public paths.

## [1.6.1] - 2026-08-30

### Added

- Added arm64 Linux support to the release target matrix and native module
  builds (#591, #593).
- Adopted the generated `sc-sha-go` native module packaging for
  `sc-compose`'s own build/release pipeline (Sprint S.11, #594).

### Changed

- Phase S hotspot remediation: reduced complexity and hardened boundary
  invariants across the extractor and template-lint seams (Sprints S.1-S.5,
  #576, #577, #579, #585).
- Hardened Beads formula-runner reliability (Sprint S.8, #588).
- Fixed CI `sprint/*` branch trigger cascade (#589).
- Bumped the Rust workspace and Python distributions to `1.6.1`.

### Fixed

- Resolved Phase S phase-ending review findings (#595).

## [1.6.0] - 2026-08-28

### Added

- Added Beads (`bd`) formula composition and execution as a host-neutral
  library (`sc-composer-beads`), its CLI adapter, and typed Python bindings,
  per ADR-0021 (Sprints R.1-R.3, #555, #556, #558, #559, #560).
- Added an adversarial fuzz campaign against the Beads integration surface
  and promoted its confirmed-bug regression coverage (#564).

### Fixed

- Fixed Beads TOML formula string escaping (#566).
- Fixed a NUL-byte argv misattribution in Beads process invocation (#569).
- Fixed orphaned descendant output-cap handling in Beads runs (#567).
- Fixed a Beads render error message regression (#568).
- Fixed legacy JSON null-depth handling in Beads formula composition (#565).
- Fixed `sc-lint` bootstrap fixture version drift (#554).
- Hardened Beads output safety (#563).

### Changed

- Bumped the Rust workspace and Python distributions to `1.6.0` for the
  Beads-support release.

## [1.5.0] - 2026-08-18

### Added

- Added the generated `sc-sha-go` Go module, exposing typed UniFFI bindings
  for the canonical file and composition hash operations.
- Added a reproducible native-library release layout, target matrix, and
  conformance-vector handoff for Go consumers. See
  `docs/integrations/sc-sha-go.md` for the module path, release tags, and
  supported targets.
- Added Hermes as a first-class `RuntimeKind`, with its own `.hermes/agents`,
  `.hermes/commands`, and `.hermes/skills` resolver search chains (falling
  back to `.agents/` then `.claude/`), a `--runtime hermes` CLI value, and
  matching Python bindings (`RuntimeKind.HERMES`). Closes #146.
- Added fixed-shape TOML array-of-table extraction support, matching the
  existing JSON/YAML `ArrayIndex` structural-recursion approach: repeated
  `[[table]]` blocks now extract per-element values with a dedicated
  cardinality diagnostic on length mismatch. Flat scalar TOML extraction is
  unchanged; Jinja-loop-driven (variable-cardinality) array-of-table
  generation remains unsupported by design. Closes #511.

### Changed

- Bumped the Rust workspace and Python distributions to `1.5.0` for the
  Phase P Go-binding release.

## [1.4.1] - 2026-08-13

### Added

- Added the public `sc-composer::inspect_template_directives` API, which
  validates UTF-8 template bytes and returns classified include, import, and
  from-import statement spans without exposing MiniJinja parser internals or
  resolving filesystem targets.
- Added fail-closed include-chain validation for JSON escape modes across
  `validate`, `validate --lint`, and `render`. An included template that
  explicitly declares a mode different from the root's effective mode now
  receives the stable `ERR_JSON_MODE_INCLUDE_CONFLICT` diagnostic with the
  participating template paths and modes; matching or undeclared includes
  continue to inherit the root mode.
- Added one shared Jinja variable-expression scanner in `sc-composer` for
  template lint and validation. It returns named
  `JinjaVariableExpressionSpan` offsets, keeping comment, raw-block, and
  expression boundary handling consistent across both callers.
- Added Python diagnostic-code bindings for
  `ERR_JSON_MODE_INCLUDE_CONFLICT` and `WARN_LINT_REDUNDANT_FILTER_CHAIN` so
  the native and Python surfaces expose the same stable codes.

### Changed

- Made `RenderCheckMeta` and `CheckedOutput` metadata private after validation,
  with read-only accessors so callers cannot mutate the recorded render
  contract or provenance after a body has been checked. This closes a public
  API mutation path and is a breaking-surface change for callers that
  constructed or modified these fields directly.
- Clarified ADR-0019's scope: checked output is enforced at the `sc-compose`
  CLI emitter, while direct `sc-composer` library consumers must follow the
  named Checked-Emission Caller Contract and run `check_rendered_output` on
  `ComposeResult::rendered_text` before emission or caching. A bundled
  `compose_checked()` helper is deferred to a future Checked Library
  Composition API sprint.
- Migrated the six in-repository JSON assignment templates to explicit
  `json_escape_mode: auto`, with semantic hostile-value fixtures and a
  documented legacy compatibility fixture. See
  `docs/migration/json-escape-mode.md` for the source-shape matrix. This is
  repository-local migration evidence; cross-repository release readiness
  remains a Phase O.5 responsibility.
- Added the Phase O.5 pinned release-corpus inventory and parser-backed fuzz
  gate. The campaign records actual consumer-root counts, rejects malformed
  JSON before emission, preserves the auto/legacy compatibility probe, and
  reports external migration owners without editing their repositories. The
  1.4.1 release ships under the documented waiver in
  `docs/phase-O/evidence/o5-release-corpus.md`, with legacy-mode fallback and
  diagnostics (`WARN_JSON_LEGACY_ESCAPE_MODE`,
  `ERR_JSON_MODE_INCLUDE_CONFLICT`) covering downstream consumers until they
  migrate. The 28 external templates across six downstream roots (atm-core,
  cpo, raptor, sc-lint, synaptic-canvas, and roslyn-lint) remain migration
  work for their owners.
- Closed the Phase O CI lint-gate gap: the CI-authoritative lint profile now
  enforces the production `template-contracts` target through
  `just lint-ci-consumer` with an explicit structured pass assertion, excludes
  intentional negative and non-production test fixtures, and keeps validation
  and repository lint aligned when scanning Jinja comments and raw blocks.

### Fixed

- Preserved the underlying `serde_yaml` parse error as the source cause for
  malformed YAML frontmatter, so callers can inspect the original parser
  failure through the `ConfigError` chain instead of receiving only the
  normalized configuration diagnostic.

## [1.4.0] - 2026-08-12

### Added

- Added the standalone `sc-sha` crate to the release pipeline, together with
  the `sc-sha` Python distribution. `sc-sha` provides the portable,
  LF-normalized content and composition hashing contract consumed by
  `sc-composer` and other projects without bringing in renderer or CLI code.

### Changed

- Bumped the Rust workspace and both PyPI packages from `1.3.1` to `1.4.0`.
  This is a semver-minor release because the public `ComposePolicy`,
  `ComposeResult`, and `ExpandedTemplate` structures gained fields and the
  rendering/validation surface grew; a patch release would not be appropriate
  for literal construction by downstream users.
- Corrected the dependency-aware publish order to `sc-sha` → `sc-composer` →
  `sc-compose`. `sc-composer` has a real path dependency on `sc-sha`, so
  `sc-sha` must be available in the crates.io index before Cargo can resolve
  the published `sc-composer` package. The missing manifest entry previously
  made `cargo publish --dry-run -p sc-composer` fail.
- Added release metadata checks that keep workspace-inherited crate versions,
  explicit Cargo path-dependency pins, and the hard-coded PyPI package
  versions in lockstep, preventing Rust/Python release-version skew.

- Upgraded `anyhow` from `1.0.102` to `1.0.103` and `quick-xml` from `0.38.4`
  to `0.41.0` to resolve RUSTSEC-2026-0190, RUSTSEC-2026-0194, and
  RUSTSEC-2026-0195; removed the deprecated `cargo-deny` 0.19.4 keys from
  `deny.toml`.
- XML attribute extraction now follows `quick-xml` 0.41's XML 1.0 AVNormalize
  behavior, collapsing embedded tab, carriage-return, and line-feed characters
  to spaces after entity decoding.

## [1.3.1] - 2026-08-05

### Fixed

- Fix issue #238 where an adjacent rendered-document frontmatter block
  containing Jinja syntax was incorrectly parsed as a second YAML config block,
  causing `ERR_CONFIG_PARSE` during validation and rendering.

## [1.3.0] - 2026-08-04

This release covers all work landed on `develop` since `1.2.0`: Phases D
through J. `1.3.0` was bumped in `Cargo.toml` when Phase D landed but was
never tagged or published, so this release folds every phase merged in the
interim into the single `1.3.0` line rather than burning additional version
numbers on never-published intermediate states — none of Phases E through J
introduce a breaking or consumer-facing incompatible change.

### Added

- Phase D (D.1 through D.4, plus D.1-py through D.4-py): first-class nested
  template support with stacked frontmatter passes, brace-count-aware variable
  discovery, multi-pass composition, `render --all`, pass-scoped CLI variable
  groups, `verify`, multi-pass `template-init`, and tandem Python bindings for
  the library-owned Phase D surface.
- ADR-0010: a narrowly-scoped stability-policy exception for
  `Renderer::with_delimiters`, documenting why the constructor's move from a
  panic path to `Result<Self, RenderError>` ships in the `1.3.0` line without
  a major-version bump.
- Phase E (E.1 through E.3): recursive structured-input support for
  `--var-file` and frontmatter/`template.json` defaults — arrays of objects,
  jagged scalar arrays, and other finite nested JSON/YAML value trees (closes
  issue #157) — plus the reusable `adversarial-fuzzing` skill (coordinator and
  bounded background probe agents) that classifies confirmed rendering-boundary
  bugs and promotes them into permanent regression tests.
- Phase G (G.1 through G.7): the first `sc-compose extract` feature —
  deterministic recovery of scalar string variable bindings from a known
  `.xml.j2` template plus its rendered XML output, exposed through the CLI and
  matching `sc_composer` library/Python API. Extraction uses structural
  occurrence matching and fails closed (an explicit unsupported/ambiguous
  result) instead of silently returning a wrong value for repeated sibling
  tags or unsupported Jinja constructs. Includes a corpus of realistic and
  adversarial extraction fixtures promoted into permanent Rust/Python/CLI
  regression coverage.
- Phase H (H.1 through H.8): `sc-compose extract` and the underlying
  library/Python API now support JSON, YAML, and TOML rendered-output
  extraction alongside XML, using the same fail-closed, string-value report
  model and structural provenance (closes issue #193's JSON/YAML/TOML gaps).
- Phase I (I.1 through I.6): a first-class `raw` extraction mode for Markdown
  and other plain-text documents, reused by XML block/mixed-content extraction
  so a placeholder occupying an XML element's content can recover a full
  text-plus-markup block (closes issue #193 Gap 1), plus narrow, observable
  normalization of non-XML preamble text before the document root during
  rendered-XML extraction (closes issue #193 Gap 5).
- Phase J (J.1 through J.4): internal decomposition of the CLI argument/
  JSON-capability surface, the validation-state assembly and diagnostic-policy
  layers, and the frontmatter parser/normalizer, reducing hot-spot risk
  (issue #212) with zero public-API or behavior change.

### Fixed

- `Renderer::with_delimiters` no longer panics on invalid delimiters; it now
  returns a typed `RenderError`, and the CLI/Python surfaces document the same
  fail-closed behavior.
- Multi-pass validation now discovers undeclared tokens per pass and direct
  `render_all()` calls correctly apply frontmatter defaults beneath caller
  values.
- Phase D documentation now reflects the landed delimiter-hardening state,
  verify/template-init Python scope, and the point-in-time nature of the final
  consolidated review artifact snapshot.
- The artificial nested-array validation restriction that previously rejected
  valid recursive structured input is removed, while top-level var-file and
  YAML string-key boundaries are preserved. `ERR_VAL_NESTED_ARRAY_UNSUPPORTED`
  remains a reserved compatibility code but is no longer emitted for supported
  recursive input values.
- Dotted expressions (e.g. `{{ user.name }}`) passed to `extract` are now
  rejected as unsupported object-field access instead of being misread as a
  literal variable name `"user.name"`.
- YAML alias/anchor expansion and JSON/YAML/XML input depth are now bounded
  during extraction parsing, closing a resource-exhaustion path where a
  malicious rendered document with recursive aliases or excessive nesting
  could exhaust the process before extraction could fail closed.
- Jinja loop-context built-ins (`loop.last`, etc.) are no longer misreported as
  undeclared variables inside a `for` scope, while a user variable literally
  named `loop` outside a loop still validates normally (closes issue #167).
- YAML merge keys (`<<: *defaults`) in var-files no longer silently discard
  inherited fields; merge-key handling is now explicit and diagnostic (closes
  issue #166).

### Changed

- Workspace version bump: `1.2.0` -> `1.3.0`.
- Internal restructuring of `crates/sc-compose/src/cli.rs`, `main.rs`,
  `var_file.rs`, and `observer_impl.rs` (Phase F) into smaller, independently
  testable modules; the CLI contract, JSON output shape, and the
  `sc-composer` pure-library boundary are unchanged.

## [1.2.0] - 2026-07-17

### Added

- Phase C (C.1 through C.3): Python bindings for sc-compose composition APIs,
  published as the `sc-compose` package on PyPI/TestPyPI.
  - Sprint C.1: maturin-based `bindings/python` crate foundation, PyO3
    extension module scaffolding, and Python packaging shape.
  - Sprint C.2: the Python API surface — `Renderer`, `ComposeRequest`,
    `ComposeResult`, `Frontmatter`/`ParsedTemplate`, resolver and validation
    types, and the `compose`/`render_template`/`resolve_profile`/`validate`
    module-level functions.
  - Sprint C.3: the release train and packaging hardening — `workflow_dispatch`
    release workflow with staged TestPyPI rehearsal and production PyPI
    publish targets, release-gate enforcement, and GitHub Release attachment
    handling.

### Fixed

- Issue #117: `__repr__` on PyO3 pyclass types (e.g. `ComposeRequest`) now
  routes correctly and produces an informative repr instead of the default
  opaque object repr.

### Changed

- Workspace version bump: `1.1.0` -> `1.2.0`.

## [1.1.0] - 2026-05-26 (updated 2026-07-15)

### Added

- Phase HTML-Report (FR-12 through FR-15): map/object variable inputs, arrays
  of objects, HTML template output, and the bundled `sprint-report-html`
  example.
- Sprint S7: `sc-compose examples` and `sc-compose templates` commands,
  including bundled examples and template-pack workflows.
- Sprint S8: release engineering and distribution support, including release
  gate automation, Homebrew tap automation, winget manifests, and idempotent
  publish handling for already-published crate versions.
- Phase A (A1 through A9): the SC-Reporting contract foundation, covering the
  report artifact catalog, producer recipe surface, source-collection and
  render-many contract, semantic diagram spec, template families, shared panel
  chrome, latest/archive policy, and publish-manifest handoff.
- Phase B (B1 through B15, integrated via PR #87): the public reporting CLI
  surface with `reports init`, `reports smoke`, `reports finalize`,
  `reports render-spec`, `reports index`, `reports verify`, and
  `reports publish-manifest`, plus the shared report scaffold, semantic-spec
  rendering path, latest/archive materialization, and publish-manifest CI
  handoff.

### Fixed

- `observer_impl.rs`: removed the `.expect()` panic risk in `health()`;
  `shutdown()` now surfaces flush errors cleanly.
- Added text-mode `observability-health` test coverage alongside the JSON
  checks.
- Consolidated the shared reporting boundary rule in `docs/requirements.md`.
- Documentation follow-ups: corrected the `requirements.md` HTML-report section
  header and added the missing H4 row to the FR coverage matrix.
- Homebrew release automation and formula rendering fixes that removed the
  manual tap-push requirement after `1.0.1`.
- PR #95: removed the stale `.atm.toml` pane-hook wiring so repo-local ATM
  configuration no longer depends on tmux pane metadata or post-send hooks.

### Changed

- Workspace version bump: `1.0.2` -> `1.1.0`.
- Sprint B9 / PR #85: `sc-compose` now adopts `sc-observability` `1.2.0`
  directly for CLI logging, including retained-log maintenance defaults,
  `Logger::log(...)` queue-admission semantics, and the shutdown-to-stopped
  typestate path used by `observability-health`.

## [1.0.1] - previous release

See git history prior to `v1.1.0` for earlier changes.
