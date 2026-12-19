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
| 1 | W1.1 `crates/sc-error` (contract bead, 474 production lines, budget 521); W1.2 the v1.9.0 error contract fixture, capture script and CLI reader test (budget 0). Disjoint paths: they run in parallel. | none | `just gate` on each; fixture test passes on the base before any conversion; sc-error names nothing repo-specific (ANC-009) |
| 2 | sc-composer `codes.rs`, detail types and call-site conversion; old-table removal; sc-composer-beads (the prototype cherry-pick lands before the composer chain); sc-compose-config; sc-compose-reports; sc-compose-packs; CLI and python wheel compile edits; record beads .15-.17, .19 and the sc-error record bead; w2_11. Wave 2 lands as one unit, never bead by bead: the workspace is not expected to compile in between, and w2_11 is the gating validation. | every wave-2 bead waits for W1.1 | w2_11: `cargo test --workspace`, `just lint "" windows`, both wheels, pinned-bd real-bd, per-crate sc-lint run against plan.toml caps, the byte-identity of `--json` output through the W1.2 reader (unchanged, green) |
| 3 | Beads wheel export lists and parity test (w3_3); requirements section 6 exception (comp-phase-aa.14); error catalog for docli (w3_6); version 1.10.0 (no publish; w3_4, last). | every wave-3 bead waits for w2_11 | wave-end; phase-end with pinned-bd run and `just gate`; the last wave-3 bead to land runs the per-crate sc-lint run against plan.toml caps |

Beads of waves 2 and 3 are in `wave-2.request.json` and `wave-3.request.json`; each cites
this file, ADR-0029 and the anchors. Phase landing beads: `phase-end.request.json`
(LandStack, phase review, findings audit, architect final review, re-review,
retrospective, LandPhase, stop).

The CLI `CLASS_EXIT` table and the compose wheel's `CLASS_EXCEPTION` table land in wave 2 (w2_13, w2_14).
No `error_codes()` function is built (no consumer): the compose wheel's `DiagnosticCode` class
attributes are its code export (ADR-0029 D3).

Open since phase z (ANC-006): comp-gy4re (collector `id in ()` fix, upstream) and
comp-hnh2v.2 (sc-publish re-vendor, after sc-publish #277) are related to wave 1 and do
not gate it; comp-ciq8l (`just gate`) and comp-p2i9j (`just real-bd`) landed on develop.

## Wave table and path ownership (plan hardening step 1)

Poured beads: w1_1 comp-mrhzi, w1_2 comp-ck5qc, w2_3 comp-rdh5e, w2_4 comp-wloav, w2_5 comp-h0l63 (children
comp-nisdb comp-nxw4f comp-089h9 comp-usoxp comp-ehgqd comp-slhpk, branches of w2_5, never dispatched), w2_7 comp-uogai,
w2_8a comp-72cgm, w2_8b comp-dn5hh, w2_9 comp-xsnwv, w2_10 comp-zzj8n, w2_11 comp-fdfkj (gate), w2_12 comp-l9so7,
w2_13 comp-m7kq6, w2_14 comp-992fc, w3_3 comp-l1lpw, w3_4 comp-8w1v3, w3_6 comp-q6qpc; records comp-phase-aa.14 .15 .16
.17 .18 .19 .46. Edges are the `needs` of the requests plus the edges in `post-pour-edges.md`.

| Wave | Beads (boundary: crate) | Paths (summary) | Needs |
|---|---|---|---|
| 1 | w1_1 (sc-error), w1_2 (sc-compose tests) | `crates/sc-error/**`, root Cargo.toml (member and the one `sc-error` dependency line); `scripts/capture_error_contract.py`, `crates/sc-compose/tests/error_contract.rs` and fixtures | none |
| 2 | w2_3, w2_4, w2_5 (+6 children), w2_7 (sc-composer) | `path_display.rs`; `codes.rs`, `details.rs`, include pick files; the conversion files by group; `lib.rs`, `error.rs`, `error/**`, `diagnostics/*`, `messages.rs` | w2_3 -> w2_4 -> w2_5 -> w2_7, w2_8a -> w2_4 |
| 2 | w2_8a, w2_8b (sc-composer-beads; w2_8a also CLI bead files and beads wheel `src`) | `crates/sc-composer-beads/**`, `commands/bead.rs`, `config_context.rs`, two manifests; then ten `src/*.rs` files | w1_1; w2_8b after w2_7, w2_8a |
| 2 | w2_9 (reports), w2_10 (packs), w2_12 (config) | each crate and its manifest | w2_7; w2_7; w1_1 |
| 2 | w2_13 (CLI), w2_14 (python wheel) | `crates/sc-compose/src/**`; five `bindings/python/src` files | w2_13: w2_8a, w2_8b, w2_9, w2_10, w2_12, w1_2; w2_14: w2_7, w2_9, w2_10, w2_12 |
| 2 | records .15 .16 .17 .18 .19 .46, gate w2_11 | document sections; w2_11 owns `sc-lint.toml` | each record after its code bead; w2_11 after w2_8b, w2_13, w2_14, w1_2 and the records |
| 3 | w3_3 (beads wheel python), w3_6 (catalog), .14, w3_4 (versions) | `bindings/sc-composer-beads-python/python|tests`; `schemas/`, `docs/errors/**`, catalog tests; requirements 6 and ADR-0010; manifests | w2_11; w3_4 after w3_3, w3_6, .14 |

Numbers. Critical path: 11 beads, `w1_1 -> w2_3 -> w2_4 -> w2_5 -> w2_7 -> w2_8b -> w2_13 -> .15 -> w2_11 -> w3_6 -> w3_4`
(10 without the record bead .15). Width: 5 beads at once at most (wave 2: w2_8b, w2_9, w2_10 plus records .16 and .19; three
dev beads), wave 1: 2, wave 3: 3. Count: 24 beads (17 dev and gate beads, 7 records; the six w2_5 children are branches).
The chain is long because one error type is removed from sc-composer: its consumers cannot be converted until the
replacement constructors exist (w2_4) and no user of the old types remains (w2_5, w2_7); the CLI also needs reports, packs, config
and beads; wave 3 serializes the finished tables and bumps versions over the final manifests.

Mechanical path check (script over the poured `paths` of the requests): within a wave no dev bead shares a path with another,
except pairs ordered by `needs` that edit one file in turn (w2_3 then w2_4 on `lib.rs`; w2_8a then w2_8b on the beads crate;
w2_8a then w2_13 on `commands/bead.rs` and `config_context.rs`; w2_4, w2_5, w2_7 on sc-composer `lib.rs`, `error.rs`,
`resolver.rs`, `messages.rs`, `error/*`). `CHANGELOG.md` (append-only lines) and `Cargo.lock` (generated) are shared by design.
Re-cuts made: the root `Cargo.toml` `sc-error` dependency line moved to w1_1 (w2_4 and w2_8a drop the `=1.9.0` copies in their
prototype picks); `sc-lint.toml` moved to w2_11 (w2_4, w2_7, w2_8a, w2_12 no longer edit it); `crates/sc-compose/Cargo.toml`
is w2_8a's only (removed from w2_13); w2_13 edits `commands/bead.rs` and `config_context.rs` only after w2_8a.

Stated exception, branch naming: hexide branches are `wave/phase-aa-<n>` (Rand's ruling and hexide-bd-lite 0.1.21); this
overrides the guideline's `sprint/<phase>-<n>-<slug>` and the branches are not renamed.

## Owner decisions

Closed: comp-phase-aa.2 (semver; Rand ruled the minor bump 1.10.0 on 2026-12-18; record bead
comp-phase-aa.14 writes the named requirements section 6 exception and w3_4 waits for it),
comp-phase-aa.20 (`ConfigWarning` keeps its enum; `code()` returns `sc_error::Code`).

Open:

| Bead | Question | Recommended |
|---|---|---|
| comp-phase-aa.3 | Scope | sc-compose-config in, sc-sha and its two adapters out |

## Records amended in this phase

Each baseline record that states the old error shape is amended by its own record bead,
blocked by the code bead that changes what it describes (never edited by the code bead
itself): requirements section 6 and ADR-0010 (comp-phase-aa.14, wave 3, before w3_4), FR-23.10
(comp-phase-aa.15), architecture sections 4, 8 (lines 532-541, 561), 8.3, 11 and 18.1 for the composer
(comp-phase-aa.16), architecture 18.1 last row and ADR-0021 (comp-phase-aa.17),
architecture packs section (comp-phase-aa.18), error-code-registry class column and its beads
rows (comp-phase-aa.19), and the sc-error entries (requirements section 3, architecture
section 3, migration-notes, CLAUDE.md rule 14; comp-phase-aa.46). Beads .15-.19 and .46 are all wave
2 (FR-23.10, the registry and the ADR-0021 edit land in the same wave). `docs/project-plan.md` carries
the phase aa section and replaces the Release Rules dependency bullets by a pointer to
CLAUDE.md and `boundaries/*`. Historical phase and sprint documents are deliberately unchanged
(`docs/phase-*/`, `docs/plans/phase-*` other than aa). The migration mapping lives only in the
CHANGELOG lines of the beads that remove an item; code beads edit CHANGELOG lines only and no
other record.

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
   (beads; parent `2decea00`). Read them with `git show <commit>:<path>`; a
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
   checked against those caps runs on w2_11 and on the last wave-3 bead to
   land. Every file holding an `error_codes!` call (`codes.rs` in each crate)
   is excluded data (ADR-0029 D2): its `sc-lint.toml`
   `[line_counts.exclusions]` entry is written by w2_11, the one owner of
   sc-lint.toml in wave 2, and the rows cost no budget line. sc-error is counted separately, outside the repo totals. Tooling and docs beads add no
   production Rust lines.
7. Gates. `just gate` (`just lint "" windows`, all 15 steps, then `just test`)
   on every wave-1 bead and on the landing bead of each later wave; the
   pinned-bd real-bd run (`just real-bd`) where sc-composer-beads or bead CLI
   code changes. Wave 2: per bead only `cargo check -p <crate>` and `cargo test
   -p <crate>` (the workspace is not expected to compile between beads; the wave
   lands as one unit when w2_11 passes `cargo test --workspace`). Wave 3: `just lint "" windows`
   and `just test`; maturin develop plus full pytest for wheel beads; `cargo
   xwin test --no-run` where cfg(windows) or path code changes.
8. Edges. Wave-2 beads wait for W1.1 (comp-phase-aa.4.1); every wave-3 bead
   waits for w2_11, the last wave-2 bead. Cross-wave edges are added with `bd dep add`
   after the earlier wave pours.
9. Closing. Remove the dev worktree when the bead lands. A question
   mid-bead means the brief is thin: report to arch-comp, do not guess.

## Cross-repo follow-up (not blocking)

sc-observability adds `Logger::log_error(&sc_error::Error)` and takes over the
`sc-error` crate; then the CLI drops its own logging function. ATM adoption is
ATM's work.

## Error catalog for sc-docli

Bead w3_6 delivers the ADR-0029 D7 catalog, with doc-lead@docli (randlee/docli#104)
as its consumer; on landing, notify doc-lead@docli and comment on
randlee/docli#104.

## Out of scope

Message wording changes, any new or renamed error code (reports and packs
declare none), any other reduction work.
