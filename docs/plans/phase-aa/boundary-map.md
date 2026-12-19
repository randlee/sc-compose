# Phase aa boundary map

Input for cutting waves 2-3 (hexide-sprint-plan-guidelines, "Cut from the boundary map").
Wave 1 is two beads in `wave-1.request.json`: `w1_1` (sc-error, comp-phase-aa.4.1) and `w1_2`
(contract fixture, comp-phase-aa.4.2). Waves 2-3 are cut from this map in `wave-2.request.json` and
`wave-3.request.json`.
Per-site rules for the composer live in ADR-0029 D2; this file points to them.

Sources (measured):

- sc-error prototype: `scratch/phase-aa-sc-error` commits `f15ee556 356958b0 699cd4e7 2decea00`
  (474 production lines; no design report ships).
- Include-slice prototype: `scratch/phase-aa-composer-include` commits `f7dd164c 8fca2307 4de217bb`.
- Beads prototype: `scratch/phase-aa-beads` commits `f67f1ef5 56f9dff9` (parent `2decea00`).
- Inventories taken at develop `7d196b7b` (`git diff 7d196b7b 7ab93a75ab81ced88407e38c2f877953f92c25a4 -- crates bindings` is empty, so they hold at the plan base): `inv-composer-2.json` (96 composer codes, 14 class
  divergences, severity and run-time code choices, construction counts) and
  `aa-design-risks.md`.
- Per-crate production counts: `uvx --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json`
  at develop `7ab93a75ab81ced88407e38c2f877953f92c25a4` (after #1232 and #1233), the one base SHA of the plan. They equal the `plan.toml` `[reduce]`
  caps for every crate, so the caps are still the true base.

## 1. Contract (wave 1, one bead)

| Contract item | Where | Bead | Settled by |
|---|---|---|---|
| `sc_error::{Error, ErrorFields, Class, ClassRow, Code, CodeRow, Severity, fill, uncovered_classes, duplicate_wires, Catalog, CatalogRow, error_codes!}` | new `crates/sc-error` (474 production lines, 6 src files, 5 test files) | `w1_1` | ADR-0029 D1, D2, Appendix A (P1-P29) |
| `Catalog` const emitted by every `error_codes!` call | same crate | `w1_1` | P19, D7 |
| Workspace member | `Cargo.toml`, `Cargo.lock` | `w1_1` | prototype diff vs develop is exactly these two files plus the crate |
| Test doubles | none needed: the macro's own sample tables (`tests/sample_table.rs`, `tests/error.rs`) are the doubles for later crates' table tests | `w1_1` | |
| Boundary files | `boundaries/sc-error/shared-library.toml` (no dependencies, CLAUDE.md rule 17) | `w1_1` | R14 |

Nothing links `sc-error` after `w1_1`. All later beads wait for it by name: `Error`,
`Class`, `Code`, `error_codes!`, `Error::{from_code, uncoded, with_class, with_severity,
with_message, with_detail, detail, fields}`, `fill`, `duplicate_wires`,
`uncovered_classes`, `Catalog`.

## 2. Boundaries (what each crate changes)

Counts are production lines (sc-lint 0.8.9) unless marked raw. "Excluded" files are the
data-only files in `sc-lint.toml` `[line_counts.exclusions]`; they are not counted today and
the `error_codes!` files are excluded the same way (ADR-0029 D2; the bead that creates each
`codes.rs` adds its exclusion), so their rows are not counted either.

### 2.1 sc-composer (cap 12440)

| Fact | Measure |
|---|---|
| Codes | 96 wires: 79 `ERR_`, 16 `WARN_`, 1 `INFO_`; by class Extract 34, Notice 17, Validation 16, Config 10, Include 8, Render 8, Resolve 3 |
| Error family files | 641 (`error.rs` 69, `error/*.rs`; `error/render.rs` 238, `core.rs` 81) |
| Diagnostics files | 376 (`diagnostics/{envelope 37, filesystem 118, record 81, schema 130}.rs`, `diagnostics.rs` 10) |
| `extract/error.rs` | 314 (+ excluded `extract/error/rows.rs` 117) |
| Error portions in other files | 181 (`write_output.rs` WriteError 62 + `append_failure` 27 + `io_error` 3; `render_check.rs` OutputCheckError 36 + check fn 87 + 7; `types.rs` three Invalid*Error 46) |
| Counted subtotal | 1512; excluded data 465 (`messages.rs` 145, `code_table.rs` 203, `rows.rs` 117) |
| `DiagnosticCode` references, non-test | 166 construction sites, 47 table rows, 6 compares, 81 files (562 lines incl. schema tables) |
| Construction call counts | `ConfigError::new` 47, `IncludeError::new` 12, `ExtractError` helpers 19 (+ ~40 via `ErrorSpec`), `WriteError` 22, `OutputCheckError` literals 6, `Diagnostic::new` 24, `ResolveError::new` 4, `with_recovery_hint` 16 |
| Include family, measured on `f7dd164c 8fca2307 4de217bb` | 12 sites, -2.0 lines per site; 10 rows = 11 lines + 3 per call; sc-composer +12 only because of a 24-line prototype bridge and a 7-line `Cow` ripple (about -19 in final shape, by subtraction) |

Contract change: `ComposeError`, the five families, `ExtractError`, `DiagnosticCode`,
`ErrorClass`, `ALL_CODES`, `CODE_ROWS`, `msg!`, `messages.rs` constants that become row text
are removed; `codes.rs` (one `error_codes!` call, 7 classes, 96 rows less the 6 `WARN_CONFIG_*`
that move to sc-compose-config, see 2.5; the file is excluded data) replaces them; `ComposeError` is an alias of
`sc_error::Error`. `WriteError`, `OutputCheckError`, `InvalidInputValueError` stay and carry
`sc_error::Code`. New free functions replace removed methods: `error_location`,
`error_column`, `include_chain`, `recovery_hints`, `diagnostics`. `public_path_display` becomes
the only verbatim-prefix rule (D4). Typed details: `IncludeChain`, `RenderLocation`,
`RecoveryHints`, validation diagnostic list.

Per-site rules the beads must carry (ADR-0029 D2):

- Family class via `with_class` at 15 sites (12 change exit status or Python exception if the
  code's class were used): `lint_operations.rs:250`; `include/expansion.rs:351,358,368`;
  `include/fingerprint.rs:38,67,88`; `resolver.rs:123` (two codes); `frontmatter/normalizer.rs:140`;
  `var_file/validate.rs:23`; `verify.rs:79`; `template_edit.rs:23,26`; `render_check.rs:39`;
  `renderer.rs:464`.
- Severity per site via `with_severity`: `validation/diagnostics.rs:58,224,264`,
  `template_lint.rs:119-140`; `ERR_VAL_MISSING_FRONTMATTER` is always Warning (row default).
- Run-time code via `Error::from_code`: `diagnostics/filesystem.rs:31-49`, `verify.rs:73-79`,
  `template_edit.rs:60-66`, `renderer.rs:484-496`, `required_paths.rs:40-54,103-119`, extract rows;
  plus the one `Error::new` run-time site in beads, `error.rs:299` (`direct_failure`).
- Multi-message codes use a `{detail}` row: `ERR_CONFIG_PARSE` (dozens), `ERR_CONFIG_READ` (~8),
  `ERR_RENDER_WRITE` (10+), `ERR_CONFIG_VARFILE` (5), `ERR_INCLUDE_NOT_FOUND` (~10).
- Code-less render error: `Error::uncoded(RENDER, ..)` at the `Renderer::with_delimiters` path
  (`renderer.rs:394`, `error/diagnostics.rs:41` substitutes `ERR_RENDER_WRITE` when projecting).
- `ERR_EXTRACT_INVALID_REQUEST` is class Config, not Extract.
- `ERR_VAL_NESTED_ARRAY_UNSUPPORTED` has no non-test construction site.

Consumers of the changed seam (each must be converted in some bead): reports, packs, beads,
CLI, python wheel, and tests that construct or match removed types (mechanical conversion,
assertions unchanged).

### 2.2 sc-composer-beads (cap 6890)

| Fact | Measure |
|---|---|
| Wires | 50 distinct `BEADS_*` wires in 52 rows (2 rows `shares` another row's wire; 46 `*_CODE` consts in `error/codes.rs`); `BeadComposeError` ~48 variants |
| Files | `error.rs` 543, `error_json.rs` 143, `error/presentation.rs` 55; excluded `error/codes.rs` 497 non-blank, `error/messages.rs` 89 |
| References to `BeadComposeError` | 296 in non-test crate source; tests/contract.rs 64; CLI 25; wheel 14 |
| Multi-row wires | `BEADS_OUTPUT_PATH_INVALID` (`codes.rs:274` vs `:283`), `BEADS_GRAPH_CONFLICT` (`:465`): `shares` rows |
| Codes with no variant | `PREVIEW_POUR_FAILED`, `POUR_FAILED` (`execute.rs:762-768`), `RECEIPT_DESERIALIZATION_FAILED`, `OUTPUT_SERIALIZATION_FAILED` (wheel `lib.rs:267,321`) |
| Special shapes | `CleanupFailed` delegates stage/code/recovery/json to its inner error (`error.rs:407,435`, `error_json.rs:41`); JSON key order `code, message, details, recovery`; Display quirks `error.rs:617-628` |
| Typed payloads (contract) | `GraphApplyPartial`, `GraphPlanChanged.changes`, `GraphEdgeMissing.edges`, `RelationRuleInvalid.reason`, `GraphIdInvalid.field` become typed details |

Contract change: `BeadComposeError`, `BeadErrorClass`, `BeadCode` rows, `*_CODE` consts, per-variant
`spec()` become `codes.rs` + alias; `error_json(&Error)` and `error_stage(&Error)` are free
functions; the crate's own `fill!` and `paths.rs` verbatim-prefix rule go (D4). Edge into
composer: `render.rs:101 compose_failure(ComposeError)` reads composer's `diagnostics()`.
Prototype `scratch/phase-aa-beads` commits `f67f1ef5 56f9dff9`: 52 rows (50 wires, 2 `shares` rows), beads 6890 -> 6736 (-154, measured with the new `codes.rs` rows counted), beads wheel -3, CLI -1; the plan's number is -298 (6890 -> 6592) with `codes.rs` excluded as data (ADR-0029 D2), which is what w2_8a's budget uses; `error_json` is the `ErrorJson` `Serialize` wrapper. The library, wheel and boundary file are cherry-picked once by the beads sprint w2_8a (after w2_4 and w2_5); the five CLI paths of the prototype are applied once by w2_13.

### 2.3 sc-compose-reports (cap 2352)

`error.rs` 64, `publish_manifest/error.rs` 61, `reporting/spec.rs` 250; 12 error types,
`ReportsError` (2 variants + `ErrorDetail` carrying a composer `DiagnosticCode`), `ReportsError::*`
20 construction sites; `Box<RenderError>` at `render_many.rs:84,240`; source-chain asserts at
`tests/public_api.rs:437,480` and `render_many.rs:350`. Contract change: declares no codes or
classes; builds errors with `sc_composer::codes::err_*` constructors plus source/context;
`ReportsError` is an alias; `PublishManifestError` folds into the same value. Waits for
sc-composer `codes.rs`, `error_location`/`recovery_hints` free functions.

### 2.4 sc-compose-packs (cap 632)

`lib.rs` 105 (`PackError`, `PackErrorKind`), `store.rs` 439 (8 `pack_error!` messages),
2 other `PackError` constructors; `PackErrorKind` and `kind()` are public; consumed by the CLI
(`commands/mod.rs:92 pack_error`) and the wheel (`packs.rs`). Contract change: no codes or classes;
uses composer constructors; `RecoveryHint` kind (`lib.rs:15,170`) read through `recovery_hints`.
Waits for sc-composer `codes.rs`.

### 2.5 sc-compose-config (cap 672)

`ConfigWarning` (6 variants, `lib.rs:146-252`, ~87 raw lines) writes the six `WARN_CONFIG_*`
wires in a 6-arm `code()`; sc-composer repeats them in `DiagnosticCode` and `code_table.rs`;
the CLI maps them again (`config_context.rs:59-66` and a 6-case test at `:171-209`); the wheel
reads `settings.warnings` (`bindings/python/src/config.rs:14,27`; beads wheel `lib.rs:10`). Only
sc-compose-config produces them. Contract change (ADR-0029 D2): declares the six rows in its
own `codes.rs` with its own class `NOTICE` and `Warning` severity; `ConfigWarning` keeps its
enum and `Settings.warnings` keeps its type (decision comp-phase-aa.20, closed: only `code()`
changes, to return `sc_error::Code`); composer's six rows and the CLI mapping go. Config declares
its own class, so every adapter table covers every crate's `CLASSES` (`uncovered_classes` over
composer, beads and config `CLASSES`). Edge: needs `sc-error` only; must not depend on
sc-composer (CLAUDE.md rule 14).

### 2.6 sc-compose CLI (cap 5120)

`command_error.rs` 145 (downcast at `:57`, variant match `:105`, `:147-150` location,
`include_chain`, `OutputCheckError` via the source chain), class-to-exit match `:227`
(Resolve/Config 3; Include/Validation/Render/Extract 2; Notice 0), second match
`commands/bead.rs:230 bead_error_exit_code` (Request 3, else 2; plus `GraphIdInvalid` 3 at
`:161-166`), `exit_codes.rs` excluded (5 lines), `config_context.rs` 139 (`config_warning_code`),
`observer_impl.rs` 391 (logs from `Error::fields()`, D6). `CommandError` constructors:
`compose` 19, `coded_with_hints` 15, `coded` 9, `usage` 7, `render_write` 7, `write_output` 1.
Contract change: one `CLASS_EXIT: &[(Class, i32)]` in `exit_codes.rs` over every library's
`CLASSES`, the second match removed, `config_warning_code` removed; exit status and `--json`
fields unchanged (D5). Waits for every library conversion (it names all their `Class` consts).

### 2.7 bindings/python (cap 2615)

`errors.rs` 254 (class match `:64-71`, `roots_err` `:93-115` special-cases `ERR_RESOLVE_ESCAPE`
and `ERR_INCLUDE_ESCAPE`, helpers `:122,132-204`; 26 helper call lines), excluded
`exception_table.rs` (11); `.pyi` lists 96 code names by hand (`_native.pyi:~75-100`);
`test_*` pins: `every_code_keeps_its_v190_python_exception` in `errors.rs`. Python exception
by class: Resolve, Include, Validation, Render, Config (also Extract), base (Notice).
Contract change: one `CLASS_EXCEPTION` table covering the composer, beads and config `CLASSES`;
the code names stay the `DiagnosticCode` class attributes (no `error_codes()` function is
built: no consumer), checked against the `.pyi` stub by the existing Rust test. The checked paths
(`checked_compose_error_to_pyerr`) read the code's class where v1.9.0 does (`render_check.rs:39`).

### 2.8 bindings/sc-composer-beads-python (cap 733)

`lib.rs` 668 (14 `BeadComposeError` references; mapping fn; uncoded `PREVIEW_POUR_FAILED`
style sites at `:267,321`), hand-kept lists `_native.pyi:5-18` and `__init__.py:7-8` (15 names
each of the 50 wires). Contract change: the `BEADS_GRAPH_*` export list is read from the built
module (w2_8a) and checked against the `.pyi`; no `error_codes()` function and no class table (one
exception, `BeadComposeError`). Waits for beads.

### 2.9 Repository files shared by several beads

| File | Edited by | Note |
|---|---|---|
| `Cargo.toml` (`[workspace.dependencies] sc-error`, members) | `w1_1` (member and the dependency line `sc-error = { path = "crates/sc-error", version = "1.9" }`, caret, ADR-0029 D1), version bead w3_4 (1.10.0; leaves the caret line) | one owner per edit |
| `boundaries/sc-error/shared-library.toml` | `w1_1` | contract-crate registry file |
| `boundaries/<crate>/*.toml` `allowed_dependencies` += `"sc-error"` | each crate's own conversion bead: `sc-composer/public-facade.toml` (prototype edited it, 3+1 lines), `sc-composer-beads/host-neutral-library.toml`, `sc-compose-config/config-adapter.toml`, `sc-compose-reports/reports.toml`, `sc-compose-packs/template-packs.toml`, `sc-compose/cli-facade.toml`, `sc-compose-py/python-adapter.toml`, `sc-composer-beads-python/python-adapter.toml` | `allowed_dependents` of those files are unchanged |
| `CLAUDE.md` | no code bead (rule 5 of intent.md); record bead comp-phase-aa.46 carries the exact new line for rule 14 | rules 2, 3, 11, 13, 15, 16 already name `sc-error`; rule 4 is a prohibition and unchanged; rule 14 (config) gains `sc-error` |
| `CHANGELOG.md` | every bead adds its own lines under `[Unreleased]` | one line per removed or changed public item |
| `sc-lint.toml` `[line_counts.exclusions]` | `w2_13`, the one owner: adds the composer, beads and config `codes.rs` entries, replaces beads' old `error/codes.rs` entry, removes the `code_table.rs` entry; `messages.rs` and `extract/error/rows.rs` entries stay | one owner in wave 2 |

## 3. Dependency edges

Cargo edges added (all depend on `sc-error`; it depends on nothing):

```
sc-error  <- sc-composer, sc-composer-beads, sc-compose-config, sc-compose-reports,
             sc-compose-packs, sc-compose (CLI), bindings/python, bindings/sc-composer-beads-python
```

Existing edges are unchanged (`sc-composer-beads -> sc-composer`, `reports/packs -> sc-composer`,
`packs -> config`, `CLI -> all libraries`, wheels per CLAUDE.md rules 3 and 13).

Bead-level edges (a bead waits for the named item, not for a file):

| Waiting bead (crate) | Waits for | Item |
|---|---|---|
| any conversion | `w1_1` | `sc_error::{Error, Class, Code, error_codes!, fill, ..}` |
| composer `codes.rs` + detail types | `w1_1` | macro and `Error` |
| composer call-site conversion | composer `codes.rs` | `sc_composer::codes::*` constructors, `with_class`/`with_severity` use |
| composer old-table removal | composer call-site conversion | no remaining `DiagnosticCode` reference |
| beads | `w1_1`; composer `diagnostics()` free fn (for `compose_failure`); composer `public_path_display` | |
| reports, packs | composer `codes.rs` and free fns (`error_location`, `recovery_hints`, `diagnostics`) | `sc_composer::codes::err_*` |
| config | `w1_1` only | `error_codes!`; composer's six rows removed in the composer bead (no code edge, a uniqueness edge: `duplicate_wires` over composer + config `ALL`) |
| CLI | composer, beads, reports, packs, config all converted | each library's `CLASSES`, `ALL`, free fns |
| python wheel | composer, reports, packs, config | `CLASSES`, `ALL`, `RecoveryHints`, `error_location` |
| beads wheel | beads | `ALL`, `error_json`, `error_stage` |
| catalog serialization (w3_6) | CLI, both wheels | `CATALOG` (already built in `w1_1`); overlay tables |

Cut constraints from the inventories (facts for the cutter, not decisions):

1. Composer's public error types are used by every other crate, so converting them breaks
   the workspace build until reports, packs, beads, CLI and the python wheel follow. The
   Include prototype shows an incremental alternative: a transitional bridge costs ~24 lines
   in the composer and keeps every other crate compiling; it is deleted when the last family
   converts.
2. Beads and config touch composer only at the edges named above, so they run in parallel
   with the composer conversion once `w1_1` lands.
3. Each external structural consumer is owned by one bead: `command_error.rs`,
   `bindings/python/src/errors.rs`, packs `lib.rs`, reports `render_many.rs` and
   `tests/public_api.rs`.
4. Hand-kept code lists: the compose wheel's `.pyi` stays checked by its existing Rust test; the
   beads wheel's `__init__.py` list is read from the built module and checked by a parity test (w2_8a).

## 4. Superseded work

Wave 1 is `w1_1` and `w1_2`. The old wave-1 set is not part of it: `just gate`
(comp-ciq8l) and `just real-bd` (comp-p2i9j) and docli 0.3.0 are on develop (#1233, #1232);
the `proto/sc-error` prototype gate is replaced by the scratch prototypes; comp-gy4re and
comp-hnh2v.2 stay open, related to wave 1 and not gating it (ANC-006 names them; placement
is arch-comp's provisional ruling, reversible).

## 5. Decisions

Owner decisions:

| Bead | Decision | Recommended |
|---|---|---|
| comp-phase-aa.2 (closed) | semver: Rand ruled the minor bump 1.10.0 (2026-12-18) | requirements section 6 gains a named exception in ADR-0010 style (comp-phase-aa.14); w3_4 waits for it |
| comp-phase-aa.20 (closed) | `ConfigWarning` shape | keep the enum; `code()` returns `sc_error::Code` |
| comp-phase-aa.3 (closed) | scope: sc-sha, its adapters, sc-compose-config vs CLAUDE.md rules 8, 14, 17 | Rand 2026-12-19: option a, config in, sc-sha and its adapters out |

Architect rulings (reversible within the phase; owner may overrule):

| Question | Ruling |
|---|---|
| Who declares the six `WARN_CONFIG_*` rows | sc-compose-config, class `NOTICE`; `ConfigWarning` keeps its enum with `code() -> sc_error::Code`; composer rows and CLI mapping removed (comp-phase-aa.3 closed: scope a) |
| `release/publish-artifacts.toml` registers `sc-error` first in `publish_order` | it is generated from `release/sc-publish-install.json` (README.sc-publish.md, `plugins/sc-publish/install.py`): w3_4 edits the `crates` array of `release/sc-publish-install.json` (add `sc-error` first, add 1 to the following `publish_order` values) and regenerates the toml; the toml is never hand-edited |
| `boundaries/sc-error/shared-library.toml` | added by `w1_1` |
| comp-gy4re, comp-hnh2v.2 | related to this phase, not wave-1 beads (ANC-006 amended by Rand 2026-12-19, "Agree") |
| Contract fixture placement | wave 1 (`w1_2`), so it predates any conversion |

## 6. Baseline records amended in this phase (not after)

Each is amended by its own record bead, blocked by the code bead that changes the thing it
describes; none is edited by `w1_1`.

| Record | Lines | What changes | Bead |
|---|---|---|---|
| `docs/requirements.md` section 6; ADR-0010 | 2559-2571; 37-46 | named minor-release exception for the sc-error change, citing Rand's 2026-12-18 ruling (comp-phase-aa.2 closed); lands before w3_4 | comp-phase-aa.14 |
| `docs/requirements.md` section 3; `docs/architecture.md` section 3 | 33-103; 62-238 | `sc-error` crate entry; the allowed-dependency lines | comp-phase-aa.46 |
| `docs/architecture.md` section 8 | 532-541, 561 | `ComposeError`/`RenderError` result types become `sc_error::Error` | comp-phase-aa.16 |
| `docs/migration-notes.md` | 126 | one line: the error-type redesign now ends at `sc_error::Error` | comp-phase-aa.46 |
| `docs/error-code-registry.md` beads rows | 192-199, 253-254 | `BeadComposeError::code()`/`class()`, the wildcard-arm sentence and `BeadComposeError::*_CODE` text | comp-phase-aa.19 |
| `CLAUDE.md` rule 14 | | adds `sc-error` (exact line in comp-phase-aa.46; no code bead edits CLAUDE.md) | comp-phase-aa.46 |
| `docs/requirements.md` FR-23.10 | 1589-1593 | beads codes are rows; `sc_error::Error` | comp-phase-aa.15 |
| `docs/architecture.md` sections 4, 8.3, 11, 18.1 (composer rows) | 297-299, 664-670, 913-938, 1877-1912 | one `sc_error::Error`, classes | comp-phase-aa.16 |
| `docs/architecture.md` 18.1 last row; ADR-0021 | 1913; 125, 160-166 | beads error type | comp-phase-aa.17 |
| `docs/architecture.md` packs | 1551-1560 | `PackError` is the shared value | comp-phase-aa.18 |
| `docs/error-code-registry.md` family column | 3-12, 29, 110, 180, 239 | class column; registry test reads the class | comp-phase-aa.19 |
| `docs/project-plan.md` | phase aa section; Release Rules 53-68 | written in the plan: the dependency bullets are replaced by a pointer to CLAUDE.md and `boundaries/*` | |

FR-23.10 (.15), the registry (.19) and the ADR-0021 edit (.17) are all wave 2, so the three land together. ADRs 0013, 0015 and 0023 get no edit; historical phase and sprint documents are deliberately unchanged. The migration mapping (each removed type to its
replacement) lives only in the CHANGELOG lines of the beads that remove items.
