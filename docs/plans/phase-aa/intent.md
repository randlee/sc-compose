# Phase aa: intent

## Goal

One shared error value, `sc-error`, with each library declaring its errors once
through `error_codes!` (ADR-0029), so error handling is consistent across
library, CLI and both wheels, and adding an error touches one row.

## Waves

Review mode per wave (Rand: aggressive on the first round or two, conservative on
the last): wave 1 aggressive, wave 2 aggressive, wave 3 conservative. Every wave has
a hexide review, a quality-mgr review, triage and report bead; dev beads of the next
wave never wait on them.

| Wave | Delivers | Needs | Gate |
|---|---|---|---|
| 1 | W1.1 `crates/sc-error` and its boundary file (contract bead, 548 production lines, budget 603: the 474 of the prototype plus 74 for the compile-time placeholder check; version 0.1.0); W1.2 the v1.9.0 error contract fixture and CLI reader test (budget 0). Disjoint paths: they run in parallel. | none | `just gate` on each; fixture test passes on the base before any conversion; sc-error names nothing repo-specific (ANC-009) |
| 2 | sc-composer (w2_4 codes, details, `public_path_display`, Include pick; w2_5 conversion; w2_7 removal); the beads sprint w2_8a (library, wheel, export list); reports w2_9; packs w2_10; config w2_12; CLI w2_13; python wheel w2_14; the wave-2 top layer and landing checks w2_15; record beads .15-.19 and .46. Wave 2 lands as one unit, never bead by bead: the workspace is not expected to compile in between. | w1_1 (for w2_4, w2_8a, w2_12) | Wave-2 landing checks, owned by w2_15 alone: its criteria in `wave-2.request.json` are the one list, the first is `just gate`. w2_15 is the top layer of the wave-2 stack and leaves it green (Green point): a failure is fixed in that top layer or by the owning bead's dev on its layer; lower layers may be red |
| 3 | Error catalog for docli (w3_6); version 1.10.0 (no publish; w3_4, last); requirements section 6 exception (comp-phase-aa.14). | w2_13, w2_14 (for w3_6) | wave-end; phase-end with the bd 1.3.4 real-bd run and `just gate`; the last bead to land (w3_4) runs the per-crate sc-lint run against plan.toml caps |

Beads of waves 2 and 3 are in `wave-2.request.json` and `wave-3.request.json`; each cites
this file, ADR-0029 and the anchors. Phase landing beads: `phase-end.request.json`
(LandStack, phase review, findings audit, architect final review, re-review,
retrospective, LandPhase, stop).

The CLI `CLASS_EXIT` table and the compose wheel's `CLASS_EXCEPTION` table land in wave 2 (w2_13, w2_14).
No `error_codes()` function is built (no consumer): the compose wheel's `DiagnosticCode` class
attributes are its code export (ADR-0029 D3).

Open since phase z (ANC-006, amended 2026-12-19 by Rand: "Agree"): comp-gy4re (collector `id in ()` fix,
upstream) and comp-hnh2v.2 (sc-publish re-vendor, after sc-publish #277) are related to this phase, not
wave-1 beads; comp-ciq8l (`just gate`) and comp-p2i9j (`just real-bd`) landed on develop.

## Wave table and path ownership (plan hardening step 1)

Poured beads: w1_1 comp-mrhzi, w1_2 comp-ck5qc, w2_4 comp-wloav, w2_5 comp-h0l63, w2_7 comp-uogai, w2_8a comp-72cgm (the beads sprint),
w2_9 comp-xsnwv, w2_10 comp-zzj8n, w2_12 comp-l9so7, w2_13 comp-m7kq6, w2_14 comp-992fc, w2_15 comp-ueb4m.1 (the wave-2 top layer and landing checks; its text is the w2_15 entry of `wave-2.request.json`, the one source; the poured bead was created from it with `bd create`), w3_4 comp-8w1v3, w3_6 comp-q6qpc;
records comp-phase-aa.14 .15 .16 .17 .18 .19 .46. Edges are the `needs` of the requests plus the cross-wave edges in `post-pour-edges.md`.

| Wave | Bead (boundary) | Owns (summary) | Needs |
|---|---|---|---|
| 1 | w1_1 (sc-error) | `crates/sc-error/**`, root Cargo.toml (member and the one `sc-error` dependency line), `boundaries/sc-error/shared-library.toml` | none |
| 1 | w1_2 (sc-compose tests) | `crates/sc-compose/tests/error_contract.rs` and fixtures | none |
| 2 | w2_4 (sc-composer) | `codes.rs`, `details.rs`, `path_utils.rs`, the 20 Include-pick files (listed in the bead, with the next editor of each), its `sc-lint.toml` exclusion line | w1_1 |
| 2 | w2_5 (sc-composer) | conversion files by group (checklist in the bead), `lib.rs`, `error.rs`; deletes `error/{core,config,include,resolve,validation,render,diagnostics}.rs`, the legacy enum, `BoxedError` and the family exports (finding .47) | w2_4 |
| 2 | w2_7 (sc-composer) | deletions: `DiagnosticCode`/`ErrorClass` (`diagnostics/schema.rs`), `code_table.rs` and its `sc-lint.toml` exclusion line, `fill`, `msg!`, `messages.rs` consts, lib.rs exports | w2_5 |
| 2 | w2_8a (beads sprint: sc-composer-beads, its wheel, its boundary file) | `crates/sc-composer-beads/**`, wheel `src`, `python`, `tests`, its `sc-lint.toml` exclusion swap | w2_4, w2_5, w1_1 |
| 2 | w2_9 (reports), w2_10 (packs) | each crate, manifest, boundary file | w2_5 |
| 2 | w2_12 (sc-compose-config) | `crates/sc-compose-config/**`, boundary file, its `sc-lint.toml` exclusion line | w1_1 |
| 2 | w2_13 (CLI) | `crates/sc-compose/**`, `cli-facade.toml`, the five prototype CLI paths | w2_8a, w2_9, w2_10, w2_12, w1_2 |
| 2 | w2_14 (python wheel) | eight `bindings/python/src` files (errors.rs, enums.rs, exception_table.rs, functions.rs, packs.rs, types/policy.rs, reports.rs, types/results.rs) plus `wire.rs`, manifest, boundary file; `errors.rs` is its alone (w2_4 restores it from the base after its pick; the pick's one line is written here) | w2_9, w2_10, w2_12 |
| 2 | w2_15 (sc-compose; top layer of the stack, runs `just gate` first) | no planned file; the fix commits that leave the top of the stack green; evidence log in its PR | w2_13, w2_14, w2_7 |
| 2 | records .15 .16 .17 .18 .19 .46 | document sections | `post-pour-edges.md` |
| 3 | w3_6 (catalog; module sc-error, test modules in six crates and two wheels) | `schemas/`, `docs/errors/**`, catalog tests | w2_13, w2_14 |
| 3 | w3_4 (versions; module release) | manifests, release files | w3_6 (edge, finding .51); lands after .14 by landing sequence |

Numbers. Critical path: 6 beads, `w1_1 -> w2_4 -> w2_5 -> w2_8a -> w2_13 -> w3_6`; w3_4 follows w3_6 (finding .51) and nothing follows w3_4, so the longest chain through it is 7 beads (inside PLAN-SCOPE-001 below). Width: at most 5 dev beads at once: after w2_5 lands, w2_7, w2_8a, w2_9 and w2_10 (4), plus w2_12 only if it has not finished (it needs only w1_1 and normally runs beside w2_4 and w2_5); then w2_13 and w2_14 (2); then w2_15 (1); wave 1: 2; wave 3: 1 at a time (w3_4 waits for w3_6). Count: 21 beads (14 dev beads, one sprint each, and 7 records). w2_13 and w2_14 do not wait for w2_7 (they write `sc_error::fill` and compile against w2_5's result); records .16 and .19 follow w2_7.

Ruling (PLAN-SCOPE-001): architect ruling under Rand delegation 2026-12-19 ('Your choice'): a chain up to 7 deep is accepted; each edge consumes named code.

`ComposeError` ownership: w2_5 owns the name. It deletes the old enum (with its impls and the family files it orphans, finding .47: -568 lines moved from w2_7)
and adds `pub use sc_error::Error as ComposeError;`; every other bead writes `ComposeError` for `sc_error::Error`;
no `LegacyComposeError` exists.

Path check (over the poured `paths` of the requests): within a wave no dev bead shares a path with another, except
pairs ordered by `needs` that edit one file in turn: sc-composer `lib.rs`, `error.rs`, `messages.rs`, `error/*`, `resolver.rs`,
`diagnostics/filesystem.rs`, `preflight.rs` (w2_4's pick hunks, then w2_5 (with the family and `error/*` deletions of finding .47), then w2_7's other deletions; each edits only what its bead names). `CHANGELOG.md` (append-only
lines), `Cargo.lock` (generated) and `sc-lint.toml` (each `codes.rs` creator or deleter edits its own `[line_counts.exclusions]` line, ADR-0029 D2) are shared by design. Root `Cargo.toml` `sc-error` line and
`boundaries/sc-error/shared-library.toml` are w1_1's; `bindings/python/src/errors.rs` is w2_14's only (w2_4 restores it from the base after its pick; the pick's one line is written by w2_14); `crates/sc-compose/**` including the five CLI
paths of the beads prototype is w2_13's only (the beads sprint restores them from the base); `public_path_display` is built on
`lexical_display` (path_utils.rs), one rule.

Stated exception, branch naming: hexide branches are `wave/phase-aa-<n>` (Rand's ruling and hexide-bd-lite 0.1.21); this
overrides the guideline's `sprint/<phase>-<n>-<slug>` and the branches are not renamed.

## Owner decisions

Closed: comp-phase-aa.3 (scope; Rand 2026-12-19: option a, sc-compose-config in, sc-sha and its two adapters out),
comp-phase-aa.2 (semver; Rand ruled the minor bump 1.10.0 on 2026-12-18; record bead
comp-phase-aa.14 writes the named requirements section 6 exception, which lands before w3_4),
comp-phase-aa.20 (`ConfigWarning` keeps its enum; `code()` returns `sc_error::Code`).

Open: none.

## Records amended in this phase

The list is `boundary-map.md` section 6: each record that states the old error shape is amended by
its own record bead (comp-phase-aa.14-.19 and .46), blocked by the code bead that changes what it
describes and never edited by the code bead itself; edges are in `post-pour-edges.md`. Beads
.15-.19 and .46 are all wave 2. `docs/project-plan.md` carries the phase aa section and replaces
the Release Rules dependency bullets by a pointer to CLAUDE.md and `boundaries/*`. Historical phase
and sprint documents are deliberately unchanged (`docs/phase-*/`, `docs/plans/phase-*` other than
aa). The migration mapping lives only in the CHANGELOG lines of the beads that remove an item; code
beads edit CHANGELOG lines only and no other record.

## Bead rules

Every bead's brief ends with "Bead rules: docs/plans/phase-aa/intent.md, Bead
rules (applies in full)." These rules apply to every bead unless it says
otherwise.

1. Sources. ADR-0029 as amended, `anchors.json`, `plan.toml` and
   `boundary-map.md` in docs/plans/phase-aa on plan/phase-aa-detail (`git show
   plan/phase-aa-detail:<path>` if absent from your base). Prototypes are
   reused, not redesigned: `scratch/phase-aa-sc-error` commits `f15ee556 356958b0
   699cd4e7 2decea00` (sc-error), `scratch/phase-aa-composer-include` commits `f7dd164c
   8fca2307 4de217bb` (Include family), `scratch/phase-aa-beads` commits `f67f1ef5 56f9dff9`
   (beads; parent `2decea00`). `scratch/phase-aa-det-a` and `scratch/phase-aa-det-b` are unused alternative sc-error prototypes and are not a source for any bead. A bead that names no cherry-pick has no source: its brief states "SOURCE: none", its budget was measured on an unpublished scratch copy that is not a source, and the dev writes the designed result. Read them with `git show <commit>:<path>`; a
   prototype-backed bead is `cherry-pick branch <name> commits <list>` with no deltas
   beyond those it names. Base = the wave
   integration branch named in the bead's metadata at base_commit.
2. Error API. Per-row constructors from `error_codes!`, named as the row
   name lower-cased with its prefix kept (`err_config_parse`). `Error::new(code,
   &[&dyn Display])` is for the macro and sc-error tests only. Other entries:
   `Error::from_code(code, &text).with_message(&text)` for a code chosen at run time (sites named in
   the beads; `from_code` binds only the first param, so a multi-param row gets the whole text as `detail`) and `Error::uncoded(class, message)` for the v1.9.0 code-less render
   error. A code with several v1.9.0 messages has the row template `{detail}`
   and the call site passes `fill(CONST, ..)`. A wire with several v1.9.0 rows
   is one row per variant with `shares WIRE`. Reports and packs declare no
   codes or classes. Accessors are free functions; value-dependent hints travel
   as the `RecoveryHints` detail; a v1.9.0 family class is kept with
   `Error::with_class` at the sites [ADR-0029 D2 as of 82fbf01d](https://github.com/randlee/sc-compose/blob/82fbf01d/docs/adrs/0029-one-error-value-per-library.md) lists; a per-site severity with
   `Error::with_severity`; `Class` and `Code` compare by `ptr::eq`; `fill` never
   panics. Codes live at `<crate>::codes::<CONST>` and `<crate>::codes::ALL`,
   never glob-exported. A future `errors` CLI command is its own bead and
   carries the obligations of any new command (FR-22, FR-26, FR-31).
3. Contract. Unchanged versus v1.9.0: wire codes, class, exit status, `--json`
   field names/types/presence, Python exception types, recovery arrays,
   rendered template output and the bd command line; message wording is not
   contract. "Unchanged" means unchanged assertions: test sites that construct
   or match removed types are converted mechanically. The proof is the W1.2
   fixture test (`crates/sc-compose/tests/error_contract.rs`), which no
   conversion bead edits.
4. Evidence. A bead that adds new behaviour (new tests for a new API) shows its
   new test failing on the base and passing after. A conversion bead shows its
   tests green before and after with assertions unchanged. Delete a test only
   when a named test covers the same behaviour.
5. Quality. No flaky tests (no sleeps, races or timing; bounded child
   processes, controlled inputs). No lint suppression (the one exception is a
   reasoned `allow` scoped to a generated item inside the sc-error macro). No
   golden regeneration. Private items made dead by the change are deleted in
   the same change. Each public type or accessor removed or changed gets one
   CHANGELOG.md Unreleased line naming its replacement. A bead does not edit
   CLAUDE.md. Never hand-edit installed or generated files
   (`.atm-bd/hexide-bd-lite/**`, `.claude/skills/**`, `plugins/sc-publish/**`);
   fix at the source repository and re-install.
6. Budget. Every bead carries `line_budget` = measured net production lines
   times 1.10-1.20 (growth) or 0.80-0.90 (removal), arithmetic shown in the
   brief; test lines never count. The `plan.toml` `[reduce]` caps are the hard
   limit: a breach is a wave-end finding. The caps are measured at develop
   `7ab93a75ab81ced88407e38c2f877953f92c25a4`. One per-crate sc-lint 0.8.9 run
   (`uvx -q --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json`)
   checked against those caps runs in the wave-2 landing checks and on w3_4. Every file holding an `error_codes!` call (`codes.rs` in each crate)
   is excluded data (ADR-0029 D2): the bead that creates or deletes it edits its own `sc-lint.toml`
   `[line_counts.exclusions]` line in the same change (w2_4, w2_8a, w2_12, w2_7), and the rows cost no budget line. Intermediate sizes are not checked: the caps are checked once, on the integrated tree, by w2_15 after w2_7 and w2_13. sc-error is counted separately, outside the repo totals. Tooling and docs beads add no
   production Rust lines.
7. Gates. `just gate` (`just lint "" windows`, all 15 steps, then `just test`)
   on every wave-1 bead and on the landing bead of each later wave; the
   real-bd run on bd 1.3.4 (`just real-bd`) where sc-composer-beads or bead CLI
   code changes. Wave 2: per bead only `cargo check -p <crate>` and `cargo test
   -p <crate>` (the workspace is not expected to compile between beads; the wave
   lands as one unit when the wave-2 landing checks (Waves table, Gate) pass, run by w2_15, which needs w2_13, w2_14 and w2_7, so the composer is at its cap-checked size (no `DiagnosticCode`/family type left) when they run). Wave 3: `just lint "" windows`
   and `just test`; maturin develop plus full pytest for wheel beads; `cargo
   xwin test --no-run` where cfg(windows) or path code changes.
8. Edges. An edge exists only where the waiting bead consumes code (a named type, fn, const or file) the
   other writes. In-pour edges are the `needs` of the requests; cross-wave edges are the one table in
   `post-pour-edges.md`, added with `bd dep add` after the earlier wave pours and checked by the phase lead before land_stack.
9. Closing. Remove the dev worktree when the bead lands. A question
   mid-bead means the brief is thin: report to arch-comp, do not guess.

## Plan data (common to every wave-2 and wave-3 bead)

Records: ADR-0029 (`docs/adrs/0029-one-error-value-per-library.md`) D1-D7; anchors in `docs/plans/phase-aa/anchors.json` (ANC ids as cited
by the bead); `boundary-map.md` sections for the bead's crate. Plan data, committed on the plan branch (code agents use
`git show plan/phase-aa-detail:<path>` or the plan worktree): `composer-rows.md` (every row), `message-templates.md` (the 180 positional-to-named message template rows of five crates, with the render test rule; consumers w2_5, w2_8a, w2_9, w2_10, w2_13), `composer-sites.md` (public shape,
with_class, with_severity, run-time codes, removed items and CHANGELOG lines, budget arithmetic, every production site by file:line),
the compiler lists every consumer of a removed item outside sc-composer. Gates are rule 7; tests are deterministic
(no sleeps, no timing, no network); no lint suppression; module label and `metadata.phase=aa` as poured. Cross-wave edges are
listed in `post-pour-edges.md`.

## Cross-repo follow-up (not blocking)

sc-observability adds `Logger::log_error(&sc_error::Error)` and takes over the
`sc-error` crate; then the CLI drops its own logging function. ATM adoption is
ATM's work.

## Error catalog for sc-docli

Bead w3_6 delivers the ADR-0029 D7 catalog, with doc-lead@docli (randlee/docli#104)
as its consumer; on landing, notify doc-lead@docli and comment on
randlee/docli#104. Rand 2026-12-19 kept the overlays (the wheel doc source): three overlay files generated
from `CLASS_EXIT` / `CLASS_EXCEPTION`, `CLASS_OVERRIDDEN`, the `omitted` list and one snapshot test per
overlay; the separate `.with_class` count test and `test_error_catalog.py` were dropped (covered by
`every_code_keeps_its_v190_python_exception`, `beads_codes_keep_the_v190_exit_rule` and the code-table
coverage tests); w3_6 line budget stays 0 (tests are not counted). Edges w3_6 -> w2_13, w2_14 stay.

## Out of scope

Message wording changes, any new or renamed error code (reports and packs
declare none), any other reduction work.

## Green point (PLAN-CRIT-007)

Rand, 2026-12-19: "Fix the build on the top of stack". Wave 2 beads land as
stacked layers on `wave/phase-aa-2`. A lower layer may be red while the
consumers it breaks are still in higher layers. No bridge or shim is added.
The top of the stack must be green: w2_15 is that top layer. It runs the
landing checks (`just gate` first), leaves the stack green, and any failure is
fixed in the top layer or by the dev of the bead that owns the failing code on
its layer. A lower layer need not be green on its own. ANC-008 applies to the top of the stack and to the landing PR into
develop. Nothing lands on develop red.


## Plan gate 1 rulings

Reply to quality-mgr for the gate at b514776b (6 blocking, 4 distinct; 13 important; 11 minor). Format: id | fixed or rejected | one clause. Every finding was checked against the code at develop 7ab93a75 and the prototype branches first; none was rejected (none asked for closure_type or owned_paths metadata, a new process artifact, or contradicted a Rand ruling in intent.md, ADR-0029 or anchors.json). The critical path stays 6 beads; the only new edges are off it (.15 to w2_13, .19 to w2_12).

- 1 | fixed | verified: `sc_error::fill` copies `{0}` literally; all five crates' positional consts (composer 120, beads 13, reports 19, packs 14, CLI 14, the last two crates share the defect the gate named for three) are converted by the table in `message-templates.md` (code, old, new per row), bound by first appearance so call sites keep their argument order; each crate's messages table test renders every row through `sc_error::fill` and asserts no `{` remains; `fill` is not extended (ADR-0029 D1/D4 fix named placeholders); w2_10 drops the wrong catalog.rs:52 entry.
- 2 | fixed | verified: reports.rs (10 `reports_error_to_pyerr` uses plus the use line) and types/results.rs (`code => enum` at :50, :67; `.as_str()` at :80) added to w2_14 paths and sites with a `wire` getter arm in wire.rs; budget -9 becomes -6 (arithmetic: -10 measured +3 arm, x0.8-0.9, not re-measured).
- 3 | fixed | verified: the json holds 4 crates, the toml 7; w3_4 first adds config, packs and reports to the json, then sc-error at order 1 and the renumber 1-8; check: the manifest diff (python tomllib set of `[[crates]].artifact`) lists no removed artifact.
- 4 | fixed | verified (`include_filesystem_loop` table 2, real exit 3; `BEADS_GRAPH_ID_INVALID` request-parse exit 3, V190 row 2): fixture `exit` = captured; the generator requires captured == table row except the two named `expect_exit: 3` cases (an explicit list), and the reader asserts `exit == table_exit` unless `expect_exit` is set.
- 5, 6 | folded into 1 | same defect class, same fix.
- 7 | fixed | W1.2 case set pinned: grep over crates/sc-compose/tests, 76 of 81 wires reached, `LC_ALL=C` path then line order picks the argv source, `unix_only` rule, case count stated in the PR.
- 8 | fixed | W1.1 now carries the full `boundaries/sc-error/shared-library.toml` text with package names (`sc-compose-py`, `sc-composer-beads-python`).
- 9 | fixed | verified: w2_4 moves `include_error` with `IncludeChain` into details.rs as the thin wrapper over `with_include_chain`; the pick's call sites change only the import line; error/include.rs keeps the bridges for w2_7.
- 10 | fixed | verified: `from_code` binds the first param only; run-time sites write `from_code(code, &text).with_message(&text)`; required_paths builds `Diagnostic`s from the row constructors' `message()` (not `from_code`); ADR-0029 D2 and intent.md Bead rule 2 reworded.
- 11 | fixed | verified: types.rs:67,84 are `InvalidInputValueError::new` sites (code argument only); the real `from_diagnostics` sites are composer.rs:341, render_check.rs:39 and the error.rs tests, served by one `validation_error` helper.
- 12 | fixed | verified (render_error.rs does not exist at base): w2_5 gives `RenderCause`, `located`, `in_pass_input`, `relocate`, `coded_engine_error` signatures and marks the file NEW; the -37 budget is unchanged (arithmetic, not re-measured).
- 13 | fixed | verified: the pick leaves `ComposeError::Include` and the bridges; w2_5 s6 reworded and error.rs added to the `DiagnosticCode` grep.
- 14 | fixed | verified: the existing ordered assertion fails on `dir()` order; `__all__` = SCHEMA, `sorted` GRAPH names, then the ordered tail; the test is split and renamed.
- 15 | fixed | verified: AlreadyExists goes through its own row (`destination`) with the `InspectPath` hint; `kind_code` and `kind_hints` typed; Rollback copies the original's kind, code and `RecoveryHints`.
- 16 | fixed | verified: sites split into CONFIG-with-context, WRITE (keeps ERR_RENDER_WRITE), COMPOSE pass-through (`?`) and the no-context write family; seven per-operation consts named with text; output.rs:140 is a test; `write()` body written.
- 17 | fixed, different remedy | verified real (ADR-0029 D7 takes `version` from `env!("CARGO_PKG_VERSION")`, so the 1.9.0 snapshots go stale at the 1.10.0 bump); no `<VERSION>` placeholder (docli reads a real version): w3_4 step 7 recreates the three `docs/errors/*.errors.json` through the sanctioned first-creation path with a numstat check that only the `version` line changes. The gate's w3_4 'reruns the generator' sentence does not exist in the bead, so nothing to delete.
- 18 | fixed | `overlay_value(.., omitted: &[&str])`, key emitted only when non-empty and sorted: CLI all 11, compose wheel the 10 composer wires, beads wheel none.
- 19 | fixed | w2_15 AC4 diffs against `wave/phase-aa-1`.
- 20 | fixed | verified: the filtered command prints exactly one line (beads `direct_failure`) at the prototype tip and none at the base; w2_15 AC7 states it.
- 21 | fixed | verified (headers at lines 29, 110, 180; line 20 is the retired CLI.* history table, unchanged): w2_12 gains `config_rows_are_in_the_registry`; comp-phase-aa.19 corrected, follows w2_12 (edge in post-pour-edges.md, off the critical path) and extends the test with the class cell.
- 22 | fixed | verified: the bootstrap Cargo.lock does not exist (removed from w3_4); step 3 is unconditional for all three pyprojects.
- 23 | fixed | w2_4 commands gain clippy and `cargo xwin test --no-run -p sc-composer`.
- minor: W1.2 chain count/prefix | fixed | `generate.chain` defined with prefix/count/start.
- minor: W2.4 messages.rs ownership, test host, V190Class | fixed | w2_5 owns messages.rs, messages_tests.rs and the eight include `fill` lines; tests in `codes_tests.rs`; each consumer declares its local `V190Class`.
- minor: W2.7 acceptance grep, BoxedError | fixed | grep added; `BoxedError` is deleted.
- minor: W2.8a cfg and stale sites | fixed | `#[cfg(not(all(not(windows), test)))]` re-export; the 13 real sites listed, the nonexistent GraphPlanChanged recovery site dropped.
- minor: W2.9 write()/into_io | fixed | body written from the real `WriteError` field.
- minor: W2.13 is_escape, test sites, zip | fixed | `Code` comparison; missed test/doc sites listed; lookup by wire.
- minor: W2.14 test construction, add_code_values | fixed | test built from composer constructors; `add_code_values(module, name, &[&[Code]])` signature.
- minor: W2.15 AC3 | fixed | `BD_EXECUTABLE` named (the recipe exits 1 without it).
- minor: .15 Follows w2_8b, .15->w2_13 edge, two of three beads classes | fixed | Follows w2_8a and w2_13, edge row added; the table row names REQUEST, EXECUTION, ADAPTER through w2_13's CLASS_EXIT.
- minor: .16 verify grep | fixed | `\b` word-boundary grep.
- minor: .14/.16/.46 'records check' | fixed | replaced by runnable greps and `just lint "" windows`; .14 ADR-0010 bullet lines are 2566-2571.

## Rand review 2026-12-19

Format: item | change | Rand's words. Applied by the planner in one pass; bead text (`bd update`), the request files, this file, `post-pour-edges.md`, `boundary-map.md` and ADR-0029 were changed together.

- 1 | sc-error is version 0.1.0, independent of the workspace: w1_1 sets `version = "0.1.0"` and the root and every dependency line is the caret `0.1`; w3_4 excludes it from 1.10.0 and keeps it as its own publish entry; ADR-0029 D1/Consequences amended; decision bead comp-phase-aa.55 for the release lockstep checks | "I would start sc-error version at 0.1.0 and we will align w/ sc-observability when we move"
- 2 | w1_1 adds the `placeholders_match` const fn, a per-row `const _: () = assert!(..)` next to `ctor_matches`, four unit tests and two `compile_fail,E0080` doc tests (no trybuild in the workspace); sc-error 474 -> 548 lines, budget 521 -> 603; ADR D1 paragraph; every plan row passes (only the sc-error test row `DEMO_BAD_PLACEHOLDER` failed, removed in w1_1's test delta) | "add compile-time check"
- 3 | every bd 1.3.1 pin is 1.3.4: w2_15 changes `.github/actions/setup-beads/action.yml:8` (`default: "1.3.1"` -> `"1.3.4"`), downloads the 1.3.4 release asset, verifies its sha256 and prints `bd version`; intent and ADR say bd 1.3.4 | "we are using bd 1.3.4 today, we should not be baselining tests against stale bd version."
- 4a | ADR D1 restores P8 (dead_code caveat) | approved 2026-12-19
- 4b | ADR D1 restores P1 (Error field layout) | approved 2026-12-19
- 4c | ADR D1 restores P15 (`with_source` replaces) | approved 2026-12-19
- 4d | ADR D1 restores P22 (lints) | approved 2026-12-19
- 4e | ADR D1 restores P29 (orphan wire is reported by `duplicate_wires`); boundary-map row cites D1, not Appendix A | approved 2026-12-19
- 5a (.47) | w2_5 deletes what it orphans (error/{core,config,include,resolve,validation,render,diagnostics}.rs, the legacy enum, BoxedError, family exports; 568 lines from w2_7): w2_5 -37 -> -517, w2_7 -600 -> -120 | approved 2026-12-19
- 5b (.52) | w2_15 names how it gets bd 1.3.4 and prints `bd version` and the sha256 as evidence | approved 2026-12-19
- 5c (.50) | w3_4 step 4(iv) regeneration is required; the bootstrapped venv is made with `bootstrap_sc_compose.py --venv <tmpdir>` | approved 2026-12-19
- 5d (.51) | edge w3_4 -> w3_6 added (`bd dep add comp-8w1v3 comp-q6qpc`); w3_4 has no dependent, the longest chain is 7 beads, inside PLAN-SCOPE-001 | approved 2026-12-19
- 5e (.48) | w3_6 adds the sc-error dev-dependency, the cargo-shear ignore and the boundary entry to the beads wheel | approved 2026-12-19
- 5f (.49) | the shared `catalog_json.rs` is declared `pub mod` in every consumer (P8), so it needs no `allow` | approved 2026-12-19
- 5g (.53, .54) | wording: w2_10's `pack_error!` macro keeps its name with a retargeted body; w2_5 item 7 says ten pick lines and the test row; w3_6 says the count test is folded into the CLI overlay test | approved 2026-12-19
- 6 (.55) | decision bead comp-phase-aa.55 closed, option a: w3_4 (step 8) teaches `release_artifacts.py` an optional per-entry `version` on a `[[crates]]` entry: `verify-version-lockstep` and `verify-version` check an entry that has `version` against it and every other entry against the workspace lockstep; the sc-error entry carries `"version": "0.1.0"`; the generator (`install.py`, the toml template) passes the field through; two tests added to `test_release_artifacts.py`; non-Rust, `line_budget` stays 0 | "a" (closed: "Rand 2026-12-19: option a") Upstream: the same change goes to sc-publish develop as a PR, file and PR number named in the closing result; comp-hnh2v.2 must not re-vendor until that PR is merged.
- 7 | a real-bd test failure on bd 1.3.4 is a phase defect, reported and fixed in the phase: the fix goes in w2_15's top layer, or by the owning bead's dev for a defect in that bead's code; re-pinning an older bd is forbidden, and so is skipping or weakening the test (replaces "report to arch-comp, do not pin 1.3.1" in w2_15) | "if there is a failure on 1.3.4, it must be reported and fixed. very few people use 'out of date' bd"
