# Prototype: sc-composer-beads on sc-error (phase aa)

Scratch branch `scratch/phase-aa-beads`, from `scratch/phase-aa-sc-error` at `0e085661`.
Whole crate converted: `BeadComposeError` (48 variants), `BeadCode` spec table,
`BeadErrorClass` and the local `fill!` are replaced by one `error_codes!` table
(`src/codes.rs`) plus `sc_error::Error`. `BeadComposeError` is now
`pub type = sc_error::Error`.

## Production lines (sc-lint 0.8.9 line-counts, before `0e085661` / after)

| crate | before | after | delta |
|---|---|---|---|
| sc-composer-beads | 6890 | 6736 | -154 |
| sc-composer-beads-python | 733 | 730 | -3 |
| sc-compose | 5120 | 5119 | -1 |
| all others (incl. sc-error, sc-composer, python) | unchanged | unchanged | 0 |

Net production: -158. Test lines (not budgeted): beads -11, wheel -2, CLI +6.
Raw `git diff`: 40 files, +1693 / -2603 (includes tests).

Per file (prod): codes.rs +144 (new), error.rs -134, error_json.rs -70,
execute.rs -23, direct.rs -20, pour.rs -9, runner.rs -9, render.rs -8,
snapshot.rs -7, bead.rs +4, config_context.rs -5, lib.rs +3, others -1..-5.

- Per code row: 52 rows in 144 lines = about 2.8 lines/row (table only). The
  old spec table + enum + class + Display + code() cost 143 + ~130 more lines
  in `error.rs`/`error/codes.rs`; the table plus helpers now cost 144 + 409.
- Per construction site (about 215): net -158 over 215 = -0.7 lines/site. Sites
  shrank from struct-variant literals to one-line helper calls, but the typed
  detail newtypes and ctor helpers (about 25 helpers in `error.rs`) absorb most
  of that saving.
- Per consumer: CLI +4 bead.rs (class->exit table + test) and -5 config_context.rs;
  wheel -3; error_json.rs -70 (`BeadDiagnostic` plus `ErrorJson` wrapper).
- Lines of sc-lint function-length: first run flagged `graph::execute` (83 > limit,
  grown by the conversion). Fixed by extracting `POLICY_ERRORS` and `missing_edges`.

## Risks and how each was handled

- Two multi-row codes (shared wire): `GRAPH_PLAN_PATH_INVALID`/`OUTPUT_PATH_INVALID`
  and `GRAPH_PLAN_CHANGED`/`GRAPH_CONFLICT` are separate rows sharing a wire.
  Caveat: they are different `Code`s, so `a.code() == b.code()` is false even with
  the same wire. Predicates use `is_code(&err, &[both])`; the one test
  (`tests/graph.rs`) compares `error_code()` wires. `duplicate_wires` is checked
  in `code_table_tests` to allow only these two.
- Stage: `ROW_STAGES` table keyed by row plus free fn `error_stage(&Error)`.
  The wheel's `stage` attribute is read through it.
- Recovery: `error_recovery`; the hint text lives in the row, runtime recovery
  (GraphPlanChanged template, GraphApplyPartial uncertain text) is computed from
  typed details (`GraphChanges`, `GraphApplyPartial`).
- Typed payloads read by `error_json`/`BeadDiagnostic`: one newtype per payload
  (`Details`, `MissingEdges`, `GraphCommand`, `EdgeConflict`, `PathRule`,
  `Cleanup`, ...). `PathRule` became pub (exported) because the CLI test reads it.
- `CleanupFailed`: now the primary error plus a `Cleanup` detail;
  `cleanup_warning(&Error)` free fn delegates to `direct::cleanup_warning`
  (re-exported from `direct` to keep the module graph acyclic, see sc-boundary below).
- Codes with no variant (`PREVIEW_POUR_FAILED`, `POUR_FAILED`, the two adapter
  rows): plain rows with ctor helpers.
- Display quirks pinned by tests: kept as row messages built at construction
  (messages pass `&str`); the tests pass unchanged.
- JSON key order: serde_json lacks `preserve_order`, so an `error_json -> Value`
  would sort keys alphabetically. A `Serialize` wrapper `ErrorJson` emits
  `code, message, details, recovery` in order, nulls included. The ADR's
  Value-returning shape would break byte identity.

## sc-error API problems hit (minimal changes suggested)

1. No `Serialize` on `Error`: need a wrapper per consumer. Suggest an opt-in
   `Error::wire_parts()` returning code/message/hint.
2. `Code`/`Class` compare by address, cannot be matched; tables and `is_code` needed.
3. Shared-wire rows are unequal `Code`s (above). Suggest `Code::same_wire`.
4. No `with_source_opt`; written locally.
5. Ctor name must be repeated in each row; one typed newtype per payload.
6. No named-field accessors; JSON details are hand-built at construction.
7. `Error::new` taking a runtime `Code` is required (`direct_failure`); it exists.
8. `.map(Code::wire)` forces test crates to name `sc_error`.
9. Helpers taking owned `String`/`BeadId` trip `clippy::needless_pass_by_value`;
   helpers take references, adding call-site churn.

No sc-error source change was needed for this prototype.

## Behavior changes (documented, none visible in `--json`)

- `CleanupFailed::source()` no longer yields the primary error (it is the primary
  error plus a detail). The `direct.rs` test now asserts `to_string()` contains
  `missing-bd`.
- Sources are stored as `Arc<dyn Error>` of the io error directly rather than
  `Box<io::Error>`; `wave2_cause_regression.rs` downcasts to `std::io::Error` (2 sites).
- Dead field `exit_status` on `CookFailed`/`ActiveRegistryResolutionFailed` dropped.
- `BeadErrorClass` removed; the CLI uses a `CLASS_EXIT` table over `sc_error::Class`
  (REQUEST->3, EXECUTION and ADAPTER->2) with a test using `uncovered_classes`.
  `GraphIdInvalid` stays exit 3 via a code check.
- Boundary tomls: `sc-error` added to beads and CLI allowed dependencies. The wheel
  needed no new dependency.

## Byte-diff evidence

Base CLI built from `0e085661` vs branch binary on 20 identical failing requests
(missing request, invalid JSON, unknown schema, invalid graph ids, duplicate and
invalid variables, pour auth, relation endpoint, template/output path escapes,
output parent missing, missing template, bd unavailable, formula name required,
repour bad root, direct operand cases), each in `--json` and human mode (40 runs),
comparing exit code, stdout and stderr after normalizing only the binary name,
log timestamps and `elapsed_ms`: 40 of 40 identical, 0 different. The first run
showed differences only in timestamps and `elapsed_ms`; no content difference.
Script: scratchpad `beads/bytediff.py` (not committed).

## Checks (final tree)

- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo test --workspace --no-fail-fast`: 1881 passed, 0 failed, 41 ignored
  (same totals as base).
- `just lint "" windows`: pass, 15 steps. The base commit also passes. The first
  branch run failed two steps, both fixed in code: sc-boundary (new
  `error -> direct` module cycle through `cleanup_warning`, fixed by moving the
  function into `direct`) and function-length (`graph::execute`).
- Beads wheel: `maturin develop` in a venv, `pytest tests`: 163 passed, 3 skipped
  (BD_EXECUTABLE, pinned bd and sdist artifacts are CI-only), exception attributes
  unchanged.

## Test edits

Tests changed only in how errors are constructed or matched. `matches!` patterns
became code/message equality asserts of equal strength. Exceptions that change an
assertion's shape, all forced by the behavior changes above: the `CleanupFailed`
source check, the two io downcasts, and wire comparison for shared-wire rows.
Test-only line delta: beads -11, wheel -2, CLI +6.

## Not independently verified

- Real `bd`/Dolt paths (BD_EXECUTABLE tests are skipped locally).
- Windows/cfg(windows) builds beyond `just lint ... windows` (check-xwin step).
- Byte-identity beyond the 20 failing requests; success-path receipts are covered
  only by the existing tests.
- All numbers are from one machine; verification was solo, not by an independent verifier.
