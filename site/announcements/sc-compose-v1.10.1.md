# sc-compose v1.10.1 — One Error Contract on Every Surface (covers v1.10.0)

**Released:** December 23, 2026 · **Previous announcement:** `v1.9.0` · **Install:** [release binaries](https://github.com/randlee/sc-compose/releases/tag/v1.10.1) (preferred pinned install), `pip install --upgrade sc-compose` (Python ≥3.9, PyPI at 1.10.1), `brew install randlee/tap/sc-compose`, `winget install randlee.sc-compose`, `scoop install sc-compose`

[Changelog](https://github.com/randlee/sc-compose/blob/main/CHANGELOG.md) · [Release notes](https://github.com/randlee/sc-compose/releases/tag/v1.10.1) · [Upgrade notes](#upgrading-from-v190)

> **Both versions are covered here.** `v1.10.0` (tagged December 22) never got an announcement, and `v1.10.1` is a packaging patch that landed hours later — it carries no feature change of its own. Everything below is 1.10.0 scope; the 1.10.1 section explains why you should pin **1.10.1** and not 1.10.0. The single headline: sc-compose now reports failure through one versioned document — `sc-error/1` — on the CLI, in Rust, in Python, and in Beads, instead of six per-surface error families.

---

## Python Developer

**As a Python developer, I want one structured error object returned from every fallible call, so that my error handling stops depending on a tree of library-specific exception classes.**

This is a deliberate breaking change, and it is the reason to read the upgrade notes. Every fallible wheel function and method now returns `T | ScError` instead of raising. `ScComposeError`, `ScRenderError`, `ScValidationError`, `ScResolveError`, `ScIncludeError`, `ScConfigError`, `InvalidVariableNameError` and `InvalidProfileNameError` are gone; the `recovery_hints`, `diagnostic_kind`, `diagnostic_message` and `diagnostic_occurrence` attributes are gone with them. Check `isinstance(result, sc_compose.ScError)` — or `sc_composer_beads.ScError` in the Beads wheel — then read `code`, `class_name`, `severity`, `message`, `details`, `hints`, `cause` or `to_json()`. The Beads `BeadComposeError` is no longer raisable or picklable.

Construction moved to validating factories. The eight constructors (`VariableName`, `ProfileName`, `ConfiningRoot`, `ComposePolicy`, `PassConfig`, `ComposeRequest`, `NamedTemplateAsset`, `LoadedTemplateRequest`) are now `.create(...)` and their result must be checked for the module's `ScError`; calling the class directly raises `TypeError`, as does a missing, surplus or unknown argument. A wrong-typed argument is no longer a `TypeError` — it returns `ERR_ARGUMENT` with `details.argument` carrying `name`, `expected` and `given`, and optional typed parameters accept an explicit `None` for their documented default.

Two capabilities arrive alongside: `validate` and `verify` accept multi-pass inputs (with built-in overrides for `verify`), and `sc_compose.lint_templates()` exposes the CLI's template analyzer from Python. Wheel coordinates are unchanged — `cp39-abi3`, six platforms per package, `requires-python >=3.9`.

## Library Consumer (Rust)

**As a Rust library consumer, I want to depend on one shared error crate with a stable wire document, so that embedding composition does not mean translating another bespoke error enum.**

`ScError` is not a sc-compose type. v1.10.0 ships **`sc-error` 0.1.0** as its own dependency-free crate: neutral codes (`ERR_INTERNAL`, `ERR_ARGUMENT`, `ERR_IO`, `ERR_USAGE`), path-carrying `Error::io`, typed details through `with_detail`, recursive typed causes, and the `sc-error/1` JSON document with a published schema and a conformance reference you can run against your own producer. `sc_composer::ComposeError` is now an alias for `sc_error::Error`. `ConfigError`, `IncludeError`, `ResolveError`, `ValidationError`, `RenderError` and `ExtractError` are removed — build with `codes::err_*` and classify with `Error::class()` against `codes::CONFIG`, `codes::RESOLVE` and friends.

The accessor surface collapsed: `Error::code()` returns a `Code` (call `.wire()` / `.class()`), `DiagnosticCode`, `ALL_CODES`, `CODE_ROWS`, `ErrorClass` and `fill` are gone, and the old `.location() .column() .include_chain() .recovery_hints() .diagnostics() .attempted_paths() .backtrace()` methods are replaced by the `error_location` / `diagnostics` free functions and typed details (`Error::detail::<AttemptedPaths>()`). `write_composed` returns `sc_error::Error`; `WriteError`, `InvalidInputValueError`, the no-op Rust `validate_input_value` and `DiagnosticEnvelope::attach_error_details` are removed. `CodeRow` now requires `details` for static structured fields, and JSON envelope keys follow declaration order.

Two hygiene items worth calling out because they change resolution behaviour: `yaml_serde` and `libyaml-rs` left the dependency tree — every YAML read now goes through the one `sc-composer` decoder (`saphyr-parser`), and `input_value_from_yaml` is no longer public — and the **minimum supported Rust version is now 1.98.1** (previously 1.94.1). Renderer delimiter configuration goes through `Renderer::with_delimiters` with an explicit `TemplateEscapeMode`; the two `with_delimiters_and_*_mode` methods are removed, as is `discover_tokens_with_delimiters`.

## Beads Alchemist

**As a beads alchemist, I want formula graph errors and receipts in the same document my other tools read, so that a failed pour is diagnosable by the same machinery as a failed render.**

Beads failures now emit the `sc-error/1` document, and receipts gained `ReceiptOutput` — one printed receipt envelope shared by the CLI and the Python wheel, so the two cannot drift. Receipt diagnostics keep their legacy fields and add the complete document, which means existing consumers that read the old fields keep working while new code reads `code`, `details` and causes. The Beads stage is now truthful: the ten `BEADS_GRAPH_*` codes that used to fall back to `request` report the actual graph operation, and `BeadStage::{Request, Receipt, Output}` makes the boundary explicit. Subprocess failures split into `BEADS_BD_UNAVAILABLE` for spawn and `BEADS_BD_CAPTURE_FAILED` for capture/wait after spawn, the latter retaining an uncertain write outcome when completion cannot be captured. A cleanup failure no longer buries the primary error inside `CleanupFailed::source()`.

Relation sidecars are opt-in, not automatic: a graph request with `"expand_relation_rules": true` expands optional `<formula>.relations.json` sidecars into stable, deduplicated relation edges. The default is `false`, so 1.9.0 graphs behave exactly as before — this is the seam to open when you want declared relations poured without hand-authoring edges. Beads requests also accept optional `allowed_roots` for confined template reads, while output and Beads operations stay confined to the working directory; existing requests remain compatible.

Argument-shaped mistakes now report as such. A direct-pour formula operand that names no existing file, no registry formula, and is not a valid formula name (`..`, `-x`, `a/b`) reports `BEADS_GRAPH_ID_INVALID` instead of `BEADS_DIRECT_SOURCE_FAILED`, with exit status unchanged. `BeadOperation::{pour, repour}` expose `ALL` and `Display`, and the wire-named enums all gained `ALL` / `as_str` / `Display`.

## Task-Template Author

**As a task-template author, I want the console to tell me what failed, where, why, and what to do — the same text the JSON carries — so that I stop reaching for `--json` to reconstruct a cause chain the terminal dropped.**

Plain output now prints what the machine-readable document always knew: each cause on its own `caused by:` line, the include chain for every error that carries one, the allowed roots before the `recovery:` lines, and — for warnings, workspace recommendations and configuration warnings — the code, location, `caused by:` and `recovery:` lines their `--json` carries. Beads errors print every cause and hint. `validate` and `lint` print the `caused by:`/`recovery:` lines from their diagnostics. `extract` and `verify` print their warnings with recovery lines. Codes, exit status and `--json` output are unchanged throughout, so nothing scripted breaks.

Hints exist for 107 codes, and the catalogs now carry what documentation tools need: class descriptions plus placeholder types and descriptions, and `docs/errors/*.errors.json` with `schemas/catalog-1.json` are checked in deliberately for tooling to consume.

Three semantic corrections: unknown top-level keys in the first frontmatter block now emit `WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY` — custom data belongs under `metadata` — so a typo no longer passes silently. Templates can call `raise_exception(message)` to stop rendering with `ERR_RENDER_RAISED`. And frontmatter syntax-error columns are 1-based, matching what your editor shows. YAML tolerance went the other way: every tag 1.9.0 accepted still parses, plus any frontmatter metadata.

`sc-compose lint [<template>...]` now runs the existing template analyzer for named templates, or the repository template-contract sweep when given no arguments, replacing the former sc-lint runner output. `validate --lint --json` reports `payload.valid: false` when lint reports an error — v1.9.0 reported `true` while exiting 2.

## Release & Ops Engineer

**As a release/ops engineer, I want channel artifacts that verify before they ship, so that a tagged release is a published release rather than a follow-up ticket.**

v1.10.1 is almost entirely your release. It refreshes the publish kit, verifies ARM64 wheel tags instead of assuming them, and makes the Scoop manifest template declare its required variables (`version`, `windows_url`, `windows_sha256`, `binary`, `extract_dir`, `description`, `homepage`, `license`) so a missing input fails the render rather than emitting a broken manifest. It also normalises `publish-artifacts.toml` / `publish-channel-contracts.toml` and preserves all-probe candidate exit status, so a failing candidate reports the failure instead of a clean exit.

The reporting surface tightened three silent paths, all to `ERR_CONFIG_PARSE` (exit 3): report index and verification now reject sibling-report artifacts outside `reports/latest/<id>` using the same rule as `publish-manifest`; `publish-manifest` fails when the archive root cannot be read instead of writing `archive_root: null`; and a present-but-malformed `reporting.templates` entry in `reports/catalog/reports.toml` fails instead of quietly falling back to the bundled template. Report catalogs also accept the bundled `public_api`, `cli` and `icd` families as report kinds, smoke creates a missing output directory, and report errors keep their typed filesystem, glob and parser causes with unchanged codes.

`template-init` and `frontmatter-init` now resolve relative paths against the current directory and confine the edited target to its containing directory; a target escaping through a symlink is refused with `ERR_RESOLVE_ESCAPE`. On Windows, messages for a template path that is missing or outside the configured roots omit the verbatim `\\?\` prefix (details are unchanged).

### Why 1.10.1 and not 1.10.0

1.10.0 was tagged on December 22 and no GitHub release was cut for it; the publish kit it shipped with could not produce a verified channel set. **Do not pin 1.10.0** — 1.10.1 is the same feature scope with the publishing repaired, and it is what the release page and the published wheels carry. One caveat at time of writing: the crates.io `sc-compose` CLI crate still resolves 1.9.0 (its 1.10.1 publish is pending), so `cargo install sc-compose` gets you 1.9.0 — use the release binaries or PyPI to pin 1.10.1. The `sc-composer` library crate is published at 1.10.1.

## AI-Agent Profile Author

**As an agent-profile author, I want composed configuration and read roots to come from one layered source, so that a profile's fragments resolve from the directories I declared and nowhere else.**

This release is mostly plumbing for you rather than new surface. Layered sc-compose configuration now supplies read roots and optional path overrides to both the CLI and the Python bindings, and the new `ConfigWarning::InvalidRoot` reports a bad allowed-roots entry with unchanged code and message. The workspace-internal `sc-compose-config` crate exposes `Settings::builtin` for fileless settings, so a tool can run without a config file. Named and root constructors return shared coded errors, and configured root labels and skipped-root reasons travel as error details rather than prose. The one behaviour change to know: `WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY` fires on unknown top-level frontmatter keys, so profile frontmatter carrying custom data needs it under `metadata`.

---

## Upgrading from v1.9.0

- **Python:** every fallible call returns `T | ScError`, never raises. Replace `except`/import of the removed exception classes with `isinstance(result, ScError)` and read `code`/`details`/`hints`. Construct names and roots with `.create(...)`. Wrong-type arguments now return `ERR_ARGUMENT` instead of raising `TypeError`.
- **Rust:** `ComposeError` is `sc_error::Error`; the six per-domain error types and the old accessor methods are gone. Build with `codes::err_*`, classify with `Error::class()`. MSRV is now **1.98.1**.
- **Pinned CLI consumers (including atm-core):** failure-document readers and the renamed codes must migrate together with the pin — `ERR_VAL_ARGUMENT`, `ERR_CONFIG_MODE`, `ERR_EXTRACT_INVALID_REQUEST` and the unused `ERR_VAL_NESTED_ARRAY_UNSUPPORTED` became standard codes; file access failures use `ERR_IO`; missing template-edit targets report `ERR_RESOLVE_NOT_FOUND`; invalid extraction requests exit 3 rather than 2. `atm-bd` and any wheel consumer catching `ScConfigError` must check for a returned `ScError` instead.
- **CLI prose:** recovery text is now printed once per occurrence, alongside `caused by:` and allowed roots. Codes, exit status and `--json` are unchanged.
- **Exit-code detail:** usage failures report `ERR_USAGE` (exit 3), caught panics report `ERR_INTERNAL` (exit 2), and `--json` after `--` is treated as an operand.

---

> The reporting CLI surface (`reports init` / `smoke` / `finalize` / `render-spec` / `index` / `verify` / `publish-manifest`) and the observability contract (FR-9 to FR-11) are unchanged in v1.10.1 beyond the three `ERR_CONFIG_PARSE` tightenings listed above. No persona is skipped by this release: all six audiences gain work here, with the Python, Rust and Beads sections carrying the breaking changes.
