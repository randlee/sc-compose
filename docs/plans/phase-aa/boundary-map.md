# Phase aa boundary map

Input for cutting waves 2-3 (hexide-sprint-plan-guidelines, "Cut from the boundary map").
Waves 2-3 are not cut here: they wait for the beads prototype. Wave 1 is one contract
bead, `w1_1`, in `wave-1.request.json`.

Sources (measured):

- sc-error prototype: `scratch/phase-aa-sc-error` at `0e085661`
  (`crates/sc-error/DESIGN.md`; 474 production lines).
- Include-slice prototype: `scratch/phase-aa-composer-include` at `26f16be6`
  (`crates/sc-composer/PROTOTYPE-INCLUDE.md`).
- Inventories at develop `7d196b7b`: `inv-composer-2.json` (96 composer codes, 14 class
  divergences, severity and run-time code choices, construction counts) and
  `aa-design-risks.md`.
- Per-crate production counts: `uvx --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json`
  at plan base `7ab93a75` (develop after #1232 and #1233). They equal the `plan.toml` `[reduce]`
  caps for every crate, so the caps are still the true base.

## 1. Contract (wave 1, one bead)

| Contract item | Where | Bead | Settled by |
|---|---|---|---|
| `sc_error::{Error, ErrorFields, Class, ClassRow, Code, CodeRow, Severity, fill, uncovered_classes, duplicate_wires, Catalog, CatalogRow, error_codes!}` | new `crates/sc-error` (474 production lines, 6 src files, 5 test files) | `w1_1` | ADR-0029 D1, D2, Appendix A (P1-P29) |
| `Catalog` const emitted by every `error_codes!` call | same crate | `w1_1` | P19, D7 |
| Workspace member | `Cargo.toml`, `Cargo.lock` | `w1_1` | prototype diff vs develop is exactly these two files plus the crate |
| Test doubles | none needed: the macro's own sample tables (`tests/sample_table.rs`, `tests/error.rs`) are the doubles for later crates' table tests | `w1_1` | |
| Boundary files | none edited in `w1_1` (the prototype passed `just lint "" windows`, incl. `sc-boundary`, with none) | | see Open decisions |

Nothing links `sc-error` after `w1_1`. All later beads wait for it by name: `Error`,
`Class`, `Code`, `error_codes!`, `Error::{from_code, uncoded, with_class, with_severity,
with_message, with_detail, detail, fields}`, `fill`, `duplicate_wires`,
`uncovered_classes`, `Catalog`.

## 2. Boundaries (what each crate changes)

Counts are production lines (sc-lint 0.8.9) unless marked raw. "Excluded" files are the
data-only files in `sc-lint.toml` `[line_counts.exclusions]`; they are not counted today and
their replacement rows are.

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
| Include family, measured on `26f16be6` | 12 sites, -2.0 lines per site; 10 rows = 11 lines + 3 per call; sc-composer +12 only because of a 24-line prototype bridge and a 7-line `Cow` ripple (about -19 in final shape, by subtraction) |

Contract change: `ComposeError`, the five families, `ExtractError`, `DiagnosticCode`,
`ErrorClass`, `ALL_CODES`, `CODE_ROWS`, `msg!`, `messages.rs` constants that become row text
are removed; `codes.rs` (one `error_codes!` call, 7 classes, 96 rows less the 6 `WARN_CONFIG_*`
that move to sc-compose-config, see 2.5) replaces them; `ComposeError` is an alias of
`sc_error::Error`. `WriteError`, `OutputCheckError`, `InvalidInputValueError` stay and carry
`sc_error::Code`. New free functions replace removed methods: `error_location`,
`error_column`, `include_chain`, `recovery_hints`, `diagnostics`. `public_path_display` becomes
the only verbatim-prefix rule (D4). Typed details: `IncludeChain`, `RenderLocation`,
`RecoveryHints`, validation diagnostic list.

Per-site rules the beads must carry (ADR-0029 D2):

- Family class via `with_class` at 14 sites (11 change exit status or Python exception if the
  code's class were used): `lint_operations.rs:250`; `include/expansion.rs:351,358,368`;
  `include/fingerprint.rs:38,67,88`; `resolver.rs:123` (two codes); `frontmatter/normalizer.rs:140`;
  `var_file/validate.rs:23`; `verify.rs:79`; `template_edit.rs:23,26`; `render_check.rs:39`.
- Severity per site via `with_severity`: `validation/diagnostics.rs:58,224,264`,
  `template_lint.rs:119-140`; `ERR_VAL_MISSING_FRONTMATTER` is always Warning (row default).
- Run-time code via `Error::from_code`: `diagnostics/filesystem.rs:31-49`, `verify.rs:73-79`,
  `template_edit.rs:60-66`, `renderer.rs:484-496`, `required_paths.rs:40-54,103-119`, extract rows.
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
| Wires | 49 distinct `BEADS_*` (46 `*_CODE` consts in `error/codes.rs`); `BeadComposeError` ~48 variants |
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
Prototype pending (the figures that decide the cut of 2.2).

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
own `codes.rs` with `Warning` severity; `Settings.warnings` carries the warning value and its
typed fields; composer's six rows and the CLI mapping go. Edge: needs `sc-error` only; must
not depend on sc-composer (CLAUDE.md rule 14). The exact public shape of `ConfigWarning` is
undecided (Open decisions).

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
Contract change: one `CLASS_EXCEPTION` table, `error_codes()` from the linked `ALL` lists
(composer + config), `.pyi` parity test in the existing pytest job. The checked paths
(`checked_compose_error_to_pyerr`) read the code's class where v1.9.0 does (`render_check.rs:39`).

### 2.8 bindings/sc-composer-beads-python (cap 733)

`lib.rs` 668 (14 `BeadComposeError` references; mapping fn; uncoded `PREVIEW_POUR_FAILED`
style sites at `:267,321`), hand-kept lists `_native.pyi:5-18` and `__init__.py:7-8` (15 names
each of 49 wires). Contract change: `error_codes()` from beads' `ALL` (+ config's six if
warnings are exported), the hand lists go. Waits for beads and config.

### 2.9 Repository files shared by several beads

| File | Edited by | Note |
|---|---|---|
| `Cargo.toml` (`[workspace.dependencies] sc-error`, members) | `w1_1` (member), first dependent bead (dependency line `sc-error = { path = "crates/sc-error", version = "1.9" }`, caret, ADR-0029 D1), version bead (1.10.0) | one owner per edit |
| `boundaries/<crate>/*.toml` `allowed_dependencies` += `"sc-error"` | each crate's own conversion bead: `sc-composer/public-facade.toml` (prototype edited it, 3+1 lines), `sc-composer-beads/host-neutral-library.toml`, `sc-compose-config/config-adapter.toml`, `sc-compose-reports/reports.toml`, `sc-compose-packs/template-packs.toml`, `sc-compose/cli-facade.toml`, `sc-compose-py/python-adapter.toml`, `sc-composer-beads-python/python-adapter.toml` | `allowed_dependents` of those files are unchanged |
| `CLAUDE.md` | nobody | rules 3, 11, 13, 15, 16 already name `sc-error`; rule 14 (config) is covered by rule 17 ("any crate may depend on it") |
| `CHANGELOG.md` | every bead adds its own lines under `[Unreleased]` | one line per removed or changed public item |
| `sc-lint.toml` `[line_counts.exclusions]` | the bead that deletes an excluded data file removes its entry (`messages.rs`, `code_table.rs`, `extract/error/rows.rs`, beads `codes.rs`/`messages.rs`, per-crate `messages.rs`) | |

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
| beads wheel | beads, config | `ALL`, `error_json`, `error_stage` |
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
4. Hand-kept code lists (`bindings/python/.pyi`, beads wheel `_native.pyi` and `__init__.py`)
   are generated or checked by `error_codes()` parity tests in the same bead as the wheel table.

## 4. Existing beads superseded

`wave-1.request.json` is replaced by the single contract bead `w1_1` (sc-error crate). The
old wave-1 set is not part of this contract wave: `w1_1` (`just gate`, comp-ciq8l), `w1_2`
(`just real-bd`, comp-p2i9j) and `w1_6` (docli 0.3.0) are already on develop (#1233 `f697a514`,
`2651ef26`; #1232 `ecf5d093`); `w1_5` (prototype gate on `proto/sc-error`) is replaced by the
scratch prototypes above and the not-yet-returned beads prototype; `w1_3` (comp-gy4re collector
fix, upstream) and `w1_4` (comp-hnh2v.2 sc-publish re-vendor) are not in the new wave 1 and
remain open (ANC-006 names them as wave-1 beads; see Open decisions).

`wave-2.request.json` and `wave-3.request.json` are left as they are; arch-comp rewrites them
after the beads prototype. They contradict this design in these places:

| Existing bead | Contradiction | Disposition |
|---|---|---|
| `w2_2` create and publish `crates/sc-error` from `proto/sc-error` | the crate is `w1_1`; its paths list `boundaries/sc-error`, `release/publish-artifacts.toml`, `sc-lint.toml` | superseded by `w1_1`; its release/boundary parts are Open decisions |
| `w2_1` contract fixture from base | none; it has no edge to `w1_1` | keep, rewrite only if the cut changes |
| `w2_3` `public_path_display` | none | keep |
| `w2_4` composer `codes.rs` (96 rows) | grammar: rows now `NAME as ctor(..) => ..`; 90 rows after config takes six; `with_class`, `with_severity`, `shares` rows added | rewrite |
| `w2_5`-`w2_7` composer extract, families, old-table removal | row count, family-class table (14 sites), per-site severity, run-time codes as in 2.1; `ERR_EXTRACT_INVALID_REQUEST` class | rewrite |
| `w2_8` beads | `shares` rows for two multi-row wires; four codes without variants; `CleanupFailed` | rewrite after the beads prototype |
| `w2_9`, `w2_10` reports, packs | none in intent; constructor names `err_*` unchanged | keep, refresh counts |
| `w2_11` workspace compiles | compile-forced edits; may shrink if the cut uses a bridge (constraint 1) | rewrite |
| `w3_1`-`w3_3` CLI, wheels | `uncovered_classes`/`duplicate_wires` are the table-test helpers; config's six rows | refresh |
| `w3_4` version 1.10.0 | `sc-error` is a caret requirement and has its own `rust-version` 1.83; it is not pinned to the workspace version | state that |
| `w3_6` catalog | `CATALOG` emission is already in `w1_1` (its paths list "CATALOG emission in error_codes!"); only serialization, snapshot test, `schemas/catalog-1.json`, `docs/errors/*.errors.json` and overlays remain | narrow |
| `intent.md` wave table and bead rules 1, 2, 6, 7 | name `proto/sc-error`, `Error::new(code, Vec<String>)`, `error_codes!` row syntax without `as ctor`, `codes` module, no per-bead budget | stale; bead briefs carry the current rule themselves until arch-comp rewrites intent.md |

## 5. Open decisions (not settled by the sources)

| Decision | Recommended | Options |
|---|---|---|
| Who declares the six `WARN_CONFIG_*` rows, and the shape of `ConfigWarning` / `Settings.warnings` | sc-compose-config declares them; `Settings.warnings` holds `sc_error::Error` (Warning) with the typed fields as a detail; composer rows and CLI mapping removed | (a) as recommended; (b) composer keeps the rows and config keeps a string table (duplicate stays); (c) keep the `ConfigWarning` enum with a `code()` returning `sc_error::Code` |
| Release manifests (`release/publish-artifacts.toml`, `release/sc-publish-install.json`, generated by sc-publish) register `sc-error` before sc-composer in `publish_order` | register in the first bead that makes a published crate depend on `sc-error` (the unlisted-dependency check, comp-hnh2v.2, fires then), at the sc-publish source, not by hand | `w1_1` / first dependent / version bead |
| `boundaries/sc-error/<name>.toml` (allowed_dependents) | add with the first dependent; the prototype lint passed without one | `w1_1` / first dependent / none |
| `w1_3` (comp-gy4re) and `w1_4` (comp-hnh2v.2) placement (ANC-006 lists them as wave-1 beads) | pour them in wave 1 as disjoint, tooling-only siblings of `w1_1`, or move ANC-006's check to the phase-end | as listed, or a separate tooling wave |
| Semver: major release required by requirements.md 2559-2571 and ADR-0010:37-46 vs Rand's minor 1.10.0 | none; DECISION PENDING with Rand (placeholder in ADR-0029) | minor as ruled / amend the two records / major |
| Scope: sc-sha, its adapters, sc-compose-config vs CLAUDE.md rules 8, 14, 17 | none; DECISION PENDING with Rand (placeholder in ADR-0029) | config only (as drafted) / config + sc-sha family / neither |
| `w2_1` contract fixture placement | pour with wave 1 (no edges, disjoint paths) so the fixture predates any conversion | wave 1 / start of wave 2 |

## 6. Baseline records to amend in this phase (not after)

Each is amended by the bead that changes the thing it describes, with the CHANGELOG line;
none is edited by `w1_1`.

| Record | Lines | What changes |
|---|---|---|
| `docs/architecture.md` section 4, error module | 297-299 | one `sc_error::Error`, `codes.rs` rows |
| `architecture.md` section 8.3 | 664-670 | class-to-outcome tables |
| `architecture.md` section 11 | 913-938 | error contract and code list |
| `architecture.md` section 18.1 | 1877-1913 | beads error surface |
| `architecture.md` packs | 1551-1560 | `PackError` becomes the shared value |
| `docs/requirements.md` FR-23.10 | 1589-1593 | error-code ownership |
| error-code registry, "Error family" column | 3-11, 29, 110, 180, 239 | family column replaced by class; rows generated from `CATALOG` |
| ADR-0021 | 125, 160-166 | beads error type |
| ADR-0023 | 310-311 | error reference |
| ADR-0013 | 53-67 | error reference |
| ADR-0015 | 29 | error reference |
| `docs/project-plan.md` | phase aa section; stale Release Rules 53-68 | add phase aa, replace the stale release rules |

## 7. Migration notes (a section of the release notes and CHANGELOG)

One table maps each removed type or accessor to its replacement; the bead that removes an item
writes its row. Known rows: `ComposeError` and the five families, `ExtractError`,
`ReportsError`, `PackError`, `BeadComposeError` become `sc_error::Error` aliases;
`DiagnosticCode` becomes `sc_error::Code` (`sc_composer::codes::X`); `ErrorClass` and
`BeadErrorClass` become `sc_error::Class`; `ALL_CODES`/`CODE_ROWS` become `codes::ALL`;
`.code()`, `.class()`, `.message()` stay as `Error` methods; `.recovery_hints()`,
`.diagnostics()`, `.location()`, `.stage()`, JSON serialization become free functions
(`recovery_hints`, `diagnostics`, `error_location`, `error_column`, `include_chain`,
`error_stage`, `error_json`); `backtrace()` is removed; `WriteError`, `OutputCheckError`,
`InvalidInputValueError` carry `sc_error::Code`; `ConfigWarning` per the scope decision.

## 8. Measurements requested for the go/no-go (evidence, not gates)

- Release binary size and build time of `sc-compose` and the wheels before and after the
  conversion (not measurable at `w1_1`: nothing links the crate; measured on the first
  integration build and again at the wave-2 go/no-go).
- A 144-row `error_codes!` call at the default recursion limit (in `w1_1`'s evidence step).
- One before/after render with many missing-include probes (the error-construction hot path,
  where each failed probe now builds an `Error`).
