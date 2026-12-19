# Phase Z Wave 5: Consolidation

Status: proposed by arch-comp, 2026-12-14. Nothing is poured before Rand approves
this plan and ADR-0028.

## Rules for every bead

- **Base:** `origin/integrate/phase-z-4` @ `e753ab9e`. Work lands on
  `integrate/phase-z-5`.
- **Line budget:** net sc-lint 0.8.9 production lines, reported with and
  without the ADR-0028 exclusions. Tests have no budget.
- **No net additions:** a bead may not add net production code unless it fixes
  a defect. If its budget is unreachable without dropping behaviour, the dev
  reports the measured number and the reason to arch-comp before landing.
- **Contract:** stays at v1.9.0 (ADR-0028 D5). Items marked **[Rand]** remove a
  v1.9.0 public item and wait for his ruling. Each one approved gets a CHANGELOG
  line.
- **Measurement:** `uvx -q --from sc-lint==0.8.9 python -m sc_lint.lint_line_counts --json`,
  base vs head.
- **Gates:** full `just lint` and `just test` before every commit, the wheel
  pytest where `bindings/` changes, and `cargo xwin test --no-run` (msvc) where
  `cfg(windows)` code changes.
- **Worktrees:** a dev worktree is removed when its bead lands.
- **Prototype commits:** commit references are on the pushed prototype branches
  `proto/errtable-composer` (head `57aff52c`) and `proto/errtable-beads` (head
  `2503b54e`). Cherry-pick these commits; do not rewrite their code.

## Macro and helper definitions

Every macro and helper is defined, converted at real sites and gated (lint 0, test 0, pytest 159) on `proto/w5-macros` head `80d971c8`, one commit per item. Beads copy the definition text from that branch. Limits found: `py_getters!` emits the whole `#[pymethods]` block with an `extra {}` section (no `multiple-pymethods`); `py_fn!` was rejected for a plain `roots_err(roots)` function; `wire_enum!` callers need a direct serde dependency and the converted enums gain `as_str()` and `Display`.

## Order

1. W5.1
2. W5.2, then W5.3, W5.4 and W5.5 in parallel; W5.6 can start alongside W5.2
3. W5.7
4. W5.8 and W5.9
5. W5.10 and W5.11

Beads that share a file run in sequence:

- W5.1 → W5.3 (both touch `bindings/python/src/errors.rs`)
- W5.1 → W5.4 (`command_error.rs`)
- W5.2 → W5.5 (`execute.rs`)

## W5.1 Error tables: sc-composer, CLI, reports, packs, wheel (budget −360)

Owner: comp. Cherry-pick from `proto/errtable-composer`, in this order:

- `00a78858`, `5985a320`, `e2ffa665`, `2753d937`, `87fa5795`, `8f2a0335` and
  `be8a39f3`. These are the class design. Squash them into one commit with a
  reworded message, because `00a78858`'s body describes exit and exception
  attributes that `8f2a0335` removed.
- `3a5221e2`: `DiagnosticCode` wire spelling and class in data-only
  `diagnostics/code_table.rs`.
- `ba9765ff`: extraction error rows in data-only `extract/error/rows.rs`.
- `66d0ad4c`: `ComposeError::family()`, plus `message()`, `recovery_hints()`
  and `class()` over one family lookup.
- `81eac00f`: `ReportsError` carries its `DiagnosticCode`; `ErrorDetail::new`
  replaces `ErrorDetail::message`.
- `549bf424`: the wheel's exception classes and class routing come from
  `exception_table.rs`.
- `664df44e`: `CLASS_EXIT` table in `exit_codes.rs`.
- `165f7e4c`, `8eb39bb5`, `04210fb1` and `56f2a896`: `messages.rs` per crate
  (sc-composer 126 templates, reports 21, CLI 14, packs 19), plus
  `sc_composer::fill`.

Changes on top of the prototype:

- Export one `sc_composer::msg!` (`#[macro_export]`) and delete the four
  per-crate copies.
- Do **not** take `57aff52c` (the sc-composer-beads messages). W5.2 owns that
  crate.

Prototype measure (non-const production code): sc-composer −177, sc-compose
−62, packs −28, reports −9, wheel −84, total −360. Re-measure after the
cherry-pick. The four `messages_tests.rs` tables must pass unchanged. In the
prototype: full lint and test exit 0, 1,674 Rust tests, wheel pytest 159.

## W5.2 Error tables: sc-composer-beads (budget −25 real, plus the contract test restored)

Owner: compl. Needs W5.1 (for `sc_composer::fill`).

Cherry-pick from `proto/errtable-beads`:

- `d136600f`, `420c57af`, `9fcc6c24`, `69d3318f` and `8c98a2a4`: the code
  table over the restored `BEADS_*` consts, in `error/codes.rs`, excluded.
  `9fcc6c24` carries the v1.9.0 code contract test and the registry-doc
  agreement test.
- `12f03949`: `code_table_tests.rs` marked `#![cfg(test)]`. This is
  reclassification only; it is not counted as a reduction.
- `14854edf`, `51e720d3` and `2503b54e`: message and hint text moved to
  `error/messages.rs`, excluded.

Do **not** take `b38e8b73`, which dropped the contract tests; Rand: "We
shouldn't remove test code unless it is redundant or a liability".

Changes on top of the prototype:

- Replace the prototype's local `fill` with `sc_composer::msg!`.
- Keep the about 85-line per-variant `Display` field mapping. It replaces 77
  lines of `#[error]` attributes; ADR-0028 D2.4.

The prototype was verified by an 82-error dump (Display, `--json`, code, stage,
class, source) that was identical at the base and at head. Re-run it as a
throwaway check; do not commit it.

## W5.3 Wheel macros (budget −230 to −295)

Owner: comps. Needs W5.1.

1. **`py_getters!`** in `bindings/python/src/wire.rs`:
   - Form: `py_getters! { Type { name => clone | copy | path | paths | enum | wrap, ... } }`.
   - Replaces about 100 trivial `#[getter]` functions: `types/results.rs` (81),
     `types/policy.rs` (15) and `types/request.rs` (6).
   - Replaces the hand-written `From<X> for PyX` in `packs.rs:28,42`.
   - Keeps two path kinds: `path` uses `display().to_string()` (results.rs)
     and `fwd_path` uses `to_forward_slash` (packs.rs). They differ today and
     the difference is contract.
   - Estimate −180 to −220.
2. **`py_fn!`**: the `#[pyfunction]` tail of borrow request → call library →
   `map_err(|e| compose_error_with_roots(e, &request.root_report))` → wrap.
   - Covers about 10 sites in `functions.rs` and the `reports.rs` tail
     `path(root)? → map_err(reports_error_to_pyerr)? → X::from_native`.
   - The `discover_*` functions use `wire::wrap`.
   - The 19 `#[allow(clippy::needless_pass_by_value, reason=…)]` blocks become
     one crate-level allow with the same reason (approved by Rand 2026-12-14). Formerly pending for the lint
     change; without approval only the helper part is done.
   - Estimate −50 to −75.
3. **`warn_all(py, warnings)`**: one helper for the three `warnings.warn`
   loops (`config.rs:14-17`, `packs.rs:102-105`). About −10.

Python attribute names, return types, reprs and exception types do not change.
`test_smoke.py` and the parity tests are the oracle.

## W5.4 CLI command shape and logging (budget −150 to −220)

Owner: comp. Needs W5.1.

1. **`emit`** in `crates/sc-compose/src/commands/mod.rs`:
   - Signature: `fn emit<P: Serialize>(ctx: &CommandContext, payload: &P, warnings: &[Diagnostic], text: impl FnOnce() -> Result<(), CommandError>) -> Result<i32, CommandError>`.
   - `report_cmd(ctx, call, payload, text)` for the nine report commands.
   - `print_path(&Path)` for the repeated forward-slash `println`s.
   - Replaces the JSON-or-text branches in:
     - `reports/{scaffold,render,publish,mod}.rs`, and `print_report_result!` in
       `mod.rs:5-27`;
     - `workspace.rs:8-79`, `verify.rs:29-55`, `compose.rs:19-25,96-108,143-151,178-188`;
     - `templates.rs:58-81`, `template_init.rs:64-94`, `extract.rs:32-36`;
     - `dispatch.rs:83-105`, and `main.rs:172-184`.
   - Keep the `checked_println!` broken-pipe error, stdout/stderr order and
     warning placement.
   - Estimate −70 to −110.
2. **`observer_impl.rs`:**
   - `normalize_label<T>(requested, allowed, fallback, errors) -> T` replaces
     the three fallback functions (`456-475`) and the three repeats in
     `normalize_event_labels` (`477-519`).
   - Delete the wrappers `target_category`, `action_name` and `outcome_label`
     (`442-454`).
   - `insert_code(&mut Map, Option<DiagnosticCode>)` plus a `fields!{}` macro
     for the five `on_*_outcome` callbacks (`227-360`).
   - Log field names, messages and levels stay byte-identical; the observer
     tests in that file are the oracle.
   - Estimate −60 to −90.
3. **Receipt printers in `commands/bead.rs`:**
   - `print_receipt_output(receipt, error: Option<&BeadDiagnostic>, diagnostics, ephemeral, ctx)`
     replaces `print_refused_receipt` (`218-250`) and `print_receipt`
     (`261-292`).
   - The exit status is `VALIDATION_OR_RENDER_FAIL` if an error is present or
     the outcome is not Succeeded; otherwise `SUCCESS`.
   - Human output keeps today's refused-path order (warnings to stderr, then
     the error).
   - Estimate −22.

## W5.5 sc-composer-beads execute consolidation (budget −137) plus defect fix

Owner: compl. Needs W5.2.

1. **Remove the test-only wrappers:**
   - `execute_bead_request`, `_with_diagnostics`, `_with_runner`,
     `execute_graph_revision_with_runner`, `_with_options` and
     `_with_options_and_runner` (`execute.rs:108-246`), and their re-exports in
     `lib.rs:90-95`.
   - Add `ExecuteInput::new(request, options, runner)` with defaults: root
     None, allow_uncommitted false, host_roots `&[]`, bd None.
   - Tests in `execute.rs`, `pour.rs` and python `lib.rs:1047` move to
     `execute(ExecuteInput::new(..))`.
   - These are public Rust functions. sc-composer-beads has no users, so this
     is a release-note line only.
   - Estimate −60.
2. **`ReceiptDraft`:**
   - `ReceiptDraft { request, rendered_formula, stages, pour_mode }`, with
     `finish(outcome)` and `fail_last(&error)`. These absorb
     `failed_last_stage_receipt` and `mark_last_stage_failed`.
   - Covers the `receipt(` sites: about 15 in `execute.rs`, 7 in `pour.rs`, 3
     in `graph.rs` and 3 in `direct.rs`.
   - `rewrite_stage_paths` and public path display are applied once.
   - Estimate −30.
3. **`bd_json<T>`** in `runner.rs`:
   - `bd_json<T: DeserializeOwned>(&ProcessOutput) -> Result<T, BdJsonFailure>`,
     where `BdJsonFailure` is `Exit { status, diagnostic }` or `Parse`.
   - `run_bd(runner, executable, args, cwd)` builds the command.
   - Sites:
     - `graph.rs:185-203`, `299-327` and `697-707`;
     - `graph/apply.rs:252`;
     - `direct.rs:521-547` and `605-637`.
   - Each site keeps its own `map_err` and cause presentation. In particular:
     - cook replaces the snapshot path before the cause is computed;
     - `check_dirty` wraps `GraphReadFailed`;
     - `direct.rs` uses stderr as the io source.
   - Estimate −25.
4. **`prepare()`:**
   - One preparation step for `execute_graph` (`291-319`) and
     `execute_formula` (`321-342`): validate, clone, apply relation rules, run
     the render stage.
   - The `reserve_error` mapping is a parameter.
   - Estimate −22.
5. **Defect, test first:**
   - The revision path (`execute.rs:178-229`) calls `merge_bead_variables`
     without `validate_request_preamble(.., false)`, unlike `278-281`. With
     `render_by=sc-compose`, a pour or repour with a root may skip the
     `BEADS_VARIABLE_KEY_INVALID` check.
   - First write a test that fails at `e753ab9e`, then route both paths
     through the preamble.
   - Keep which code wins when several checks fail. The revision path checks
     pour authorization before the merge (`186-192`); keep that order.

## W5.6 Test scaffolding consolidation (no budget; every assertion kept)

Owners: comps (sc-compose tests) and compl (sc-composer, beads and Python
tests). It can start in parallel with W5.2.

1. **Shared temp-directory fixture:**
   - `crates/test-support/fs_fixture.rs`: `TempRoot(tempfile::TempDir)`
     dereferencing to `Path`, `temp_root(label)`, `write_file`, `write_bytes`,
     and a per-process counter.
   - Included with `#[path]` in each crate's `#[cfg(test)]` and integration
     tests. Add `tempfile` as a dev-dependency to reports and the wheel.
   - Replaces about 25 copies. This also fixes leaked temp directories. ~−380.
2. **sc-compose test support** (`tests/support/mod.rs`):
   - `ScComposeCommand::render_file(root, file)` and `validate_file`: 111
     sites, ~−560.
   - `run()` instead of `.output().unwrap()`: 405 sites, ~−360.
   - `json_ok(&Output) -> Value` and `json_err(&Output, exit, code) -> Value`:
     45 sites, ~−100.
3. **Extract tests:**
   - `extract_fixture(name, ext)` and `extract_run(template, rendered, format, json)`.
   - `XML_DIRTY_PREFIX_REJECTIONS` and one `EXTRACT_FAILURES` table, shared by
     the text and `--json` runners (`cli/extract.rs` and
     `json_cli/extract.rs`).
   - ~−300.
4. **sc-composer tests:**
   - `validate_template(src, policy, vars) -> ValidationReport`, plus tables
     for `required_paths.rs` and the policy pairs in `diagnostics.rs`. ~−260.
   - `file_request(root, template)` replacing 8 helpers and about 28 literals.
     ~−250.
   - `assert_has_code` and `assert_lacks_code`. ~−90.
5. **sc-composer-beads tests:**
   - `FnRunner<F>` and `ProcessOutput::test_ok`, `test_failed` and
     `test_spawn_err`.
   - `pour_input` and `normalized`/`runtime` builders.
   - Reuse `FakeRunner` from `execute.rs:978`. ~−240.
   - `tests/support/mod.rs` shared by `graph.rs` and `fuzz_regressions.rs`.
     ~−95.
6. **Python tests:**
   - `isolated_home` and `config_layout` fixtures in both conftests. ~−95.
   - `assert_extract_error` and `path_of`. ~−60.

Tests that make extra assertions stay as named tests and use only the shared
setup.

## W5.7 Removals that need no approval (budget about −110)

Owner: comp. The inventory beads `comp-phase-z.47.*` are the item list. Each
gets the covering test or the "no user" search re-run before deleting:

- Production:
  - `.47.1`, the render-check state name as an accessor on
    `RenderCheckReport`;
  - `.47.5`, pack-store root selection into sc-compose-packs;
  - `.47.8`–`.47.13`;
  - `.47.29`;
  - `.47.31`.
- Tests: `.47.2`, `.47.3`, `.47.18`–`.47.20`, `.47.22`–`.47.28`, `.47.30` and
  `.47.32`–`.47.35`.
  - Each is either redundant (the covering test is named in the bead) or a
    liability.
  - `.47.7` is dropped: its rows may be the `--json`-absent contract.

## W5.8 Path helpers (budget −15 to −25)

Owner: comps.

- `sc_composer::to_forward_slash_all(paths) -> Vec<String>`, next to
  `to_forward_slash`.
- Used by:
  - `main.rs:179-184`;
  - reports `path_utils.rs:47`, `metadata.rs:46`, `render_many.rs:49` and
    `index.rs:89`.
- `materialization.rs:21,43` goes through `write_creating_parent`, with the
  same error codes.
- Not merged: the two Windows verbatim-prefix displays (`sc-composer`
  `path_utils.rs:45-98` and beads `paths.rs:13-41`). They behave differently,
  so merging them would change receipt paths on Windows.

## W5.9 v1.9.0 dead public items (budget about −205; approved by Rand 2026-12-14, CHANGELOG line each)

Owner: comp.

- `.47.14`: `compose_with_observer_and_expanded` and its fallback chain. Its
  only caller is `tests/integration.rs:329`. ~−124.
- `.47.15`: `RecoveryHintKind::ProvideVariable`, never constructed.
- `.47.16`: `ResolverPolicy.ambiguous_without_runtime_is_error`, never read by
  the library.
- `.47.17`: `ParsedTemplate::from_parts_validated`,
  `MetadataValue::to_json_value` and `ConfiningRoot::into_inner`.
- The sc-composer entry ladders become options structs:
  - `ValidateOptions { delimiters, policy }` with `validate_with(request, observer, &ValidateOptions)`;
  - `Renderer::with_delimiters(open, close, escape)`;
  - `discover_tokens_with(text, Delimiters)`.
  - These are used by the CLI, the wheel and beads `render.rs`. ~−45.
- Kept: `RenderCheckMeta::for_template_with_format` (atm-core).
- `.47.21` keeps ADR-0019's unconstructed reasons.

## W5.10 `report-render-many --id` optional, ignored with a warning (approved by Rand 2026-12-14)

The flag is required but ignored today (CLI `--id`, wheel `id=`). The
recommendation is to make it optional, warn when it is given, and add a
CHANGELOG line.

## W5.11 Wave-end

Run an aggressive hexide wave-end with removal first: every finding states the
lines it removes. Triage designs deletions, or the smallest defect fix.

## Totals (estimates from reading code; re-measured at pour)

| Source | Production (real) |
|---|---|
| W5.1 + W5.2 error tables | −385 |
| W5.3 wheel macros (measured on proto/w5-macros 80d971c8: py_getters! −124 at 13 classes, roots_err −1, crate allow about −34) | about −175 to −185 |
| W5.4 CLI shape (measured: fields!/normalize_label −40 all sites; emit 0 net at 14 sites, about −15 to −20 total, kept for one output shape; receipt printers −22) | about −80 to −85 |
| wire_enum! moved to sc-composer (measured −28 at 5 enums) | about −45 |
| W5.5 beads execute | −137 |
| W5.7 + W5.8 | −125 to −135 |
| W5.9 [Rand] | about −205 |
| **Total** | **about −1,150 to −1,170** |

Tests: about −2,000 from scaffolding consolidation (W5.6) and the redundant
tests in W5.7. Data files: about 1,000 lines of messages and codes move into
excluded constants.
