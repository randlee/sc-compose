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
| 1 | W1.1 `crates/sc-error` and its boundary file (contract bead, 474 production lines, budget 521); W1.2 the v1.9.0 error contract fixture and CLI reader test (budget 0). Disjoint paths: they run in parallel. | none | `just gate` on each; fixture test passes on the base before any conversion; sc-error names nothing repo-specific (ANC-009) |
| 2 | sc-composer (w2_4 codes, details, `public_path_display`, Include pick; w2_5 conversion; w2_7 removal); the beads sprint w2_8a (library, wheel, export list); reports w2_9; packs w2_10; config w2_12; CLI w2_13; python wheel w2_14; the wave-2 top layer and landing checks w2_15; record beads .15-.19 and .46. Wave 2 lands as one unit, never bead by bead: the workspace is not expected to compile in between. | w1_1 (for w2_4, w2_8a, w2_12) | Wave-2 landing checks, owned by w2_15 alone: its criteria in `wave-2.request.json` are the one list, the first is `just gate`. w2_15 is the top layer of the wave-2 stack and leaves it green (Green point): a failure is fixed in that top layer or by the owning bead's dev on its layer; lower layers may be red |
| 3 | Error catalog for docli (w3_6); version 1.10.0 (no publish; w3_4, last); requirements section 6 exception (comp-phase-aa.14). | w2_13, w2_14 (for w3_6) | wave-end; phase-end with pinned-bd run and `just gate`; the last bead to land (w3_4) runs the per-crate sc-lint run against plan.toml caps |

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
| 2 | w2_5 (sc-composer) | conversion files by group (checklist in the bead), `lib.rs`, `error.rs` | w2_4 |
| 2 | w2_7 (sc-composer) | deletions: `error/*`, `diagnostics/schema.rs`, `code_table.rs` and its `sc-lint.toml` exclusion line, `messages.rs` consts | w2_5 |
| 2 | w2_8a (beads sprint: sc-composer-beads, its wheel, its boundary file) | `crates/sc-composer-beads/**`, wheel `src`, `python`, `tests`, its `sc-lint.toml` exclusion swap | w2_4, w2_5, w1_1 |
| 2 | w2_9 (reports), w2_10 (packs) | each crate, manifest, boundary file | w2_5 |
| 2 | w2_12 (sc-compose-config) | `crates/sc-compose-config/**`, boundary file, its `sc-lint.toml` exclusion line | w1_1 |
| 2 | w2_13 (CLI) | `crates/sc-compose/**`, `cli-facade.toml`, the five prototype CLI paths | w2_8a, w2_9, w2_10, w2_12, w1_2 |
| 2 | w2_14 (python wheel) | five `bindings/python/src` files, manifest, boundary file; `errors.rs` is its alone (w2_4 restores it from the base after its pick; the pick's one line is written here) | w2_9, w2_10, w2_12 |
| 2 | w2_15 (sc-compose; top layer of the stack, runs `just gate` first) | no planned file; the fix commits that leave the top of the stack green; evidence log in its PR | w2_13, w2_14, w2_7 |
| 2 | records .15 .16 .17 .18 .19 .46 | document sections | `post-pour-edges.md` |
| 3 | w3_6 (catalog; module sc-error, test modules in six crates and two wheels) | `schemas/`, `docs/errors/**`, catalog tests | w2_13, w2_14 |
| 3 | w3_4 (versions; module release) | manifests, release files | none: lands last by landing sequence, after w3_6 and .14 |

Numbers. Critical path: 6 beads, `w1_1 -> w2_4 -> w2_5 -> w2_8a -> w2_13 -> w3_6`. Width: at most 5 dev beads at once: after w2_5 lands, w2_7, w2_8a, w2_9 and w2_10 (4), plus w2_12 only if it has not finished (it needs only w1_1 and normally runs beside w2_4 and w2_5); then w2_13 and w2_14 (2); then w2_15 (1); wave 1: 2; wave 3: 2 (w3_6 and w3_4, no edge between them). Count: 21 beads (14 dev beads, one sprint each, and 7 records). w2_13 and w2_14 do not wait for w2_7 (they write `sc_error::fill` and compile against w2_5's result); records .16 and .19 follow w2_7.

Ruling (PLAN-SCOPE-001): architect ruling under Rand delegation 2026-12-19 ('Your choice'): a chain up to 7 deep is accepted; each edge consumes named code.

`ComposeError` ownership: w2_5 owns the name. It renames the old enum (and its impls and in-file tests) in error.rs to `LegacyComposeError`
(`pub(crate)`, 0 lines) and adds `pub use sc_error::Error as ComposeError;`; every other bead writes `ComposeError` for `sc_error::Error`;
w2_7 deletes `LegacyComposeError`.

Path check (over the poured `paths` of the requests): within a wave no dev bead shares a path with another, except
pairs ordered by `needs` that edit one file in turn: sc-composer `lib.rs`, `error.rs`, `messages.rs`, `error/*`, `resolver.rs`,
`diagnostics/filesystem.rs`, `preflight.rs` (w2_4's pick hunks, then w2_5, then w2_7's deletions; each edits only what its bead names). `CHANGELOG.md` (append-only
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
   `Error::from_code(code, detail)` for a code chosen at run time (sites named in
   the beads) and `Error::uncoded(class, message)` for the v1.9.0 code-less render
   error. A code with several v1.9.0 messages has the row template `{detail}`
   and the call site passes `fill(CONST, ..)`. A wire with several v1.9.0 rows
   is one row per variant with `shares WIRE`. Reports and packs declare no
   codes or classes. Accessors are free functions; value-dependent hints travel
   as the `RecoveryHints` detail; a v1.9.0 family class is kept with
   `Error::with_class` at the sites ADR-0029 D2 lists; a per-site severity with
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
   pinned-bd real-bd run (`just real-bd`) where sc-composer-beads or bead CLI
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
`git show plan/phase-aa-detail:<path>` or the plan worktree): `composer-rows.md` (every row), `composer-sites.md` (public shape,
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
