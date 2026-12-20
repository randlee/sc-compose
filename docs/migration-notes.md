# Migration and Cutover Notes

## Background

`sc-composer` and `sc-compose` were previously developed and published from inside the
`agent-team-mail` monorepo workspace. This repository (`sc-compose`) is the new standalone
home for the published crates and adapters. All future development and releases happen here.

The last versions of these crates published from the `agent-team-mail` workspace are the
baseline. This repo's first standalone release was `1.0.0`; the current standalone
release line is `1.4.1`, which stays above that baseline so crates.io version ordering
remains correct through the source-of-truth cutover and subsequent feature releases.

## ADR-0019 scope clarification

ADR-0019's checked-output enforcement claim is scoped to `sc-compose` CLI
emitters. Direct `sc-composer` library consumers receive a public
`ComposeResult::rendered_text` string, so the library boundary does not
automatically prevent a caller from emitting unchecked text.

Library consumers must follow the named **Checked-Emission Caller Contract**:
compose with the exact intended context, call `check_rendered_output` on the
complete final text, and emit or cache only the resulting `CheckedOutput`.
`OutputCheckError` denies emission. The future **Checked Library Composition
API** sprint may evaluate a small additive helper such as `compose_checked()`;
no new library API is introduced by this scope clarification.

## What Changes for Downstream Consumers

### crates.io Consumers

With the standalone release line from this repo:

- Downstream crates that depend on `sc-composer` or `sc-compose` via crates.io will
  automatically resolve to the new source with no manifest change required, as long as
  their version constraint covers the new release.
- Consumers pinned to a pre-standalone version will need to update their version pin.
- Consumers pinned to the first standalone `1.0.0` line should update to `1.1.0` if
  they want the Phase B reporting/report-publication commands described below.

### ATM Workspace (agent-team-mail)

ATM currently consumes `sc-composer` and `sc-compose` as in-workspace path dependencies.
The cutover replaces those path dependencies with crates.io version pins.

Cutover steps for the ATM workspace maintainer:

1. Confirm the target standalone version is live on crates.io.
2. In `Cargo.toml`, replace path dependency entries for `sc-composer` and `sc-compose`
   with version-pinned crates.io entries:
   ```toml
   # Before (path dependency):
   sc-composer = { path = "../sc-composer" }

   # After (crates.io pin):
   sc-composer = "1.4.1"
   ```
3. Run `cargo update` to resolve the dependency graph.
4. Run `cargo test --workspace` to verify nothing broke.
5. Delete the in-workspace crate directories for `sc-composer` and `sc-compose` once
   all dependent crates resolve cleanly.

## 1.1.0 Update Note: Phase B Reporting Surface

The `1.1.0` line adds a consumer-visible reporting surface on top of the `1.0.0`
standalone baseline. Downstream wrappers, release tooling, and human operators should
account for these new commands when adopting `develop` or promoting it to `main`.

New public CLI additions in the `1.1.0` line:

- `reports init` — bootstraps the shared report scaffold and starter catalog.
- `reports smoke` — runs the shared smoke fixture and emits report artifacts.
- `reports finalize` — writes report sidecars and optional archive copies for
  producer-owned outputs.
- `reports render-spec` — renders checked-in semantic report specs into shared report
  artifacts.
- `reports index` — summarizes latest report entrypoints and sidecars from the report
  catalog.
- `reports verify` — fails when required report evidence is missing.
- `reports publish-manifest` — writes `reports/latest/publish-manifest.json` as the
  machine-readable CI/publication handoff.

Consumer impact for the `1.1.0` line:

- shell-out integrations can now treat `sc-compose` as the canonical producer for
  shared report-scaffold initialization, verification, and publish-manifest emission,
- release automation can consume `reports/latest/publish-manifest.json` instead of
  reconstructing publish paths from ad hoc report-specific logic,
- downstream repos that only use `render`/`resolve`/`validate` do not need behavioral
  changes, but should update version pins and operator docs if they want the reporting
  workflow.

## Breaking Changes

### 1.3.0: `Renderer::with_delimiters` is now fallible

As of the 1.3.0 Phase D line, `sc_composer::Renderer::with_delimiters(open, close)`
changed from:

```rust
fn with_delimiters(open: &str, close: &str) -> Self
```

to:

```rust
fn with_delimiters(open: &str, close: &str) -> Result<Self, RenderError>
```

Consumer impact:

- external Rust callers must now handle `RenderError` when constructing a
  renderer with custom delimiters,
- invalid delimiter pairs now report a typed error instead of panicking,
- this ships in `1.3.0` under the narrow stability-policy exception documented
  in [ADR-0010](adrs/0010-renderer-delimiter-fallibility-minor-exception.md),
  rather than as a major-version bump.

This is a breaking-change release relative to the last ATM-published version. Consumers
should expect:

- **API surface changes**: The public API has been redesigned across the current
  four-sprint release plan.
  Type names, module paths, and function signatures may differ from the ATM-workspace versions.
  Review `docs/requirements.md` and `docs/architecture.md` for the authoritative API contract.
- **Error type redesign**: `ComposeError`, `ResolveError`, `IncludeError`, `ValidationError`,
  `RenderError`, and `ConfigError` have been restructured. Error code strings
  (ERR_*, WARN_*, INFO_*, BEADS_*) are stable. Since 1.10.0 every library returns
  sc_error::Error; the per-library error enums and families are removed
  (ADR-0029; the CHANGELOG names each replacement).
- **Observer API**: The observer/sink trait surface is new in this release. ATM adapters
  must implement the new traits. See `docs/atm-adapter-notes.md` for the integration guide.
- **Logging integration**: `sc-compose` now owns concrete structured logging through
  `sc-observability`. The CLI creates the logger, keeps file logging enabled for every
  command, suppresses the console sink whenever `--json` is active, and exposes
  `observability-health` for process-local sink/query health inspection.
  The current standalone line uses `sc-observability` `1.5.0` directly rather
  than adding the `sc-observe` facade at the CLI seam.
- **Template whitespace behavior**: `trim_blocks` and `lstrip_blocks` are enabled by
  default. Block tags now strip the trailing newline after the block and the leading
  indentation before the next rendered content. Templates that need the previous
  whitespace-preserving behavior must opt out with the Jinja `+` modifier, for
  example `{%+ if condition %}`.
- **Binary allocator**: `sc-compose` now installs `mimalloc` as the global allocator.
  This changes the standalone binary's allocation profile without changing the
  `sc-composer` library API.
- **CLI flags**: Some CLI flags have been renamed or added. See `docs/requirements.md` FR-7
  for the complete current flag specification.

The CLI pins both `sc-observability` and `sc-observability-types` to crates.io
`=1.5.0` with default features disabled. Its adapter uses the v2 logger and sink
contracts, registering sinks with `SinkRegistration::typed(...)`. Logger builder
and build failures produce usage exit 3 with the configured log root in context.
The infallible health interface and JSON serialization fallback remain in place.

## Observability Cutover Notes

Downstream consumers that embed `sc-composer` keep using the local observer hooks.
They do not need to adopt `sc-observability` unless they want the same structured
logging behavior as the CLI.

Downstream consumers that shell out to `sc-compose` should expect:

- a new `observability-health` command for process-local logger health,
- structured JSON command output to remain clean when `--json` is active because the
  console sink is disabled in that mode,
- `observability-health --json` to serialize `logging.query` as `null` whenever
  query/follow is unavailable in the process-local logger,
- logger-managed retained-log maintenance enabled with the upstream
  `RetainedLogPolicy::default()` settings:
  - active-log rotation at `64 MiB`
  - `10` retained rotated files
  - `7`-day retention window
  - `60`-second maintenance cadence
  - `5`-second shutdown join timeout
- file-backed logging under `SC_LOG_ROOT` when the environment variable is set, or
  `.sc-compose/logs/` under the current working directory otherwise.
- direct CLI lifecycle logging to prefer `Logger::log(...)`; `Logger::emit(...)`
  remains deprecated and is retained only as an upstream compatibility path,
- queue admission and sink durability to be treated as distinct concerns:
  `log()` / `try_log()` confirm writer-queue admission, while
  durability-sensitive paths rely on `flush()` or `shutdown()`,
- graceful shutdown to flush logger sinks before process exit while recording sink
  degradation in health counters instead of aborting command completion,
- v2 `Logger::shutdown(&self)` to return `Result<(), ShutdownError>` while
  the CLI retains the logger for post-shutdown health inspection and tracks its
  own running/stopped state; failures remain visible in health.
- For the normative rotation semantics, including rename-then-open behavior and
  Windows file-lock handling, see `docs/architecture.md` `§19.3`.
- Windows rotation compatibility is validated by the CI matrix on Windows, and the
  retained-log maintenance thread plus log-file rotation are exercised by the
  existing integration test suite on every supported platform.

## Release And Cutover Order

The first standalone crates.io release for this repo was `1.0.0`. The current release
line for this repo is `1.4.1`.

Recommended downstream cutover order:

1. Publish `sc-sha`, `sc-composer`, and `sc-compose` version `1.4.1` from this repo
   when promoting the current standalone line.
2. Verify crates.io resolution and installation using the release checklist.
3. Update downstream consumers such as ATM to the published versions.
4. Run downstream integration validation after the published release is live.

## Post-Cutover Ownership

After the first standalone release:

- All future `sc-sha`, `sc-composer`, and `sc-compose` releases come from this repo only.
- The `agent-team-mail` workspace no longer owns or publishes these crate names.
- crates.io ownership records should reflect this repo as the canonical source.
- See `docs/release-checklist.md` for the publish procedure.

## Phase O.4 JSON Assignment Template Migration

The six in-repository assignment templates migrated in Phase O.4 now declare
`json_escape_mode: auto` and use bare placeholders wherever a value occupies a
complete JSON slot. This prevents the 1.4 double-quoting regression while
preserving strings, arrays, booleans, objects, and nulls according to their
actual JSON types.

The migration is intentionally not a mechanical quote removal. Each template
has a source-shape classification in
[`docs/migration/json-escape-mode.md`](migration/json-escape-mode.md). The
`carry_forward_findings_json` field is the only reviewed raw JSON exception;
callers must provide a validated JSON fragment. The O.4 integration fixture
renders all six templates with hostile values and compares parsed semantic
values, including an injection-resistance assertion. A separate legacy
fixture proves that the old quoted shape remains valid during the deprecation
window and emits one migration warning.

O.4 provides repository-local evidence only. Cross-repository inventory,
release-candidate fuzzing, and release-readiness decisions are owned by O.5.

## Phase O.5 Release-Corpus Gate

O.5 adds a pinned, read-only inventory and parser-backed release campaign. The
source of truth is
[`docs/phase-O/release-corpus-roots.txt`](phase-O/release-corpus-roots.txt);
the path-level result is
[`docs/phase-O/evidence/o5-release-corpus.md`](phase-O/evidence/o5-release-corpus.md).
The campaign does not edit consumer repositories. Each external finding is
handed to its repository owner with the exact pinned commit, path, source
shape, expected oracle, and migration action.

The 2026-08-13 campaign scanned 40 JSON-template paths across the seven pinned
roots: 11 in the merged O.4 sc-compose root, 7 in atm-core, 7 in cpo, 3 in
raptor, 6 in sc-lint, 3 in synaptic-canvas, and 3 in roslyn-lint. The local six-template
production corpus passed hostile-value and complete-document JSON parsing.
The external roots contain 28 unannotated, manually quoted production
templates; these are owned actionable findings, so the 1.4.1 recommendation
is conditional until each owner closes them and the campaign is rerun on
merged consumer commits.

The recommendation to each owner, in order: (1) run sc-compose v1.4.1 or
later — the minimum version required to run these templates under the 1.4.0
escape-mode change, and (2) fix the templates by migrating them to explicit
`auto` mode with bare placeholders. `auto` and `legacy` are the two
available `json_escape_mode` values, listed here as possible template
configurations, not as an either/or recommendation: `legacy` is a temporary
compatibility bridge for owners who cannot migrate immediately, not a
permanent, equally-valid alternative to migrating.

Legacy mode remains a compatibility bridge, not a permanent release default.
Its removal requires a clean pinned-consumer inventory and a parser-backed
campaign covering scalar, structured, null, loop, include, conditional,
Unicode, and hostile-string inputs.
