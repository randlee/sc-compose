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
| 2 | sc-composer `codes.rs`, detail types and call-site conversion; old-table removal; sc-composer-beads; sc-compose-config; sc-compose-reports; sc-compose-packs; the workspace-compiles bead. One landing unit: the last bead lands the wave. | every wave-2 bead waits for W1.1 | last bead: workspace gates, both wheels, pinned-bd real-bd, per-crate sc-lint run against plan.toml caps, W1.2 test unchanged and green |
| 3 | CLI `CLASS_EXIT`; compose wheel `CLASS_EXCEPTION`, `error_codes()`, `.pyi` parity; beads wheel; version 1.10.0 (no publish); error catalog for docli. | wave 2 landed | wave-end; phase-end with pinned-bd run and `just gate`; the last wave-3 bead to land runs the per-crate sc-lint run against plan.toml caps |

Beads of waves 2 and 3 are in `wave-2.request.json` and `wave-3.request.json`; each cites
this file, ADR-0029 and the anchors. Phase landing beads: `phase-end.request.json`
(LandStack, phase review, findings audit, architect final review, re-review,
retrospective, LandPhase, stop).

Open since phase z (ANC-006): comp-gy4re (collector `id in ()` fix, upstream) and
comp-hnh2v.2 (sc-publish re-vendor, after sc-publish #277) are related to wave 1 and do
not gate it; comp-ciq8l (`just gate`) and comp-p2i9j (`just real-bd`) landed on develop.

## Owner decisions open

| Bead | Question | Recommended |
|---|---|---|
| comp-phase-aa.2 | Semver | keep 1.10.0 and amend requirements section 6 and ADR-0010 (record bead comp-phase-aa.14 waits for it) |
| comp-phase-aa.3 | Scope | sc-compose-config in, sc-sha and its two adapters out |

## Records amended in this phase

Each baseline record that states the old error shape is amended by its own record bead,
blocked by the code bead that changes what it describes (never edited by the code bead
itself): requirements section 6 and ADR-0010 (comp-phase-aa.14), FR-23.10
(comp-phase-aa.15), architecture sections 4, 8.3, 11 and 18.1 for the composer
(comp-phase-aa.16), architecture 18.1 last row and ADR-0021 (comp-phase-aa.17),
architecture packs section (comp-phase-aa.18), error-code-registry class column
(comp-phase-aa.19). `docs/project-plan.md` carries the phase aa section. The migration
mapping lives only in the CHANGELOG lines of the beads that remove an item.

## Bead rules

Every bead's brief ends with "Bead rules: docs/plans/phase-aa/intent.md, Bead
rules (applies in full)." These rules apply to every bead unless it says
otherwise.

1. Sources. ADR-0029 as amended, `anchors.json`, `plan.toml` and
   `boundary-map.md` in docs/plans/phase-aa on plan/phase-aa-detail (`git show
   plan/phase-aa-detail:<path>` if absent from your base). Prototypes are
   reused, not redesigned: `scratch/phase-aa-sc-error` at `0e085661` (sc-error),
   `scratch/phase-aa-composer-include` at `26f16be6` (Include family, with
   `PROTOTYPE-INCLUDE.md`), `scratch/phase-aa-beads` (beads). Read them with `git
   show <commit>:<path>`; a prototype-backed bead is `cherry-pick branch <name> commits <list>` with no deltas (SHAs TBD-proto until the prototype branches are rebased). Base = the wave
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
   limit: a breach is a wave-end finding. One per-crate sc-lint 0.8.9 run
   (`uvx -q --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json`)
   checked against those caps runs on the last wave-2 bead and on the last
   wave-3 bead to land. `error_codes!` rows count; sc-error is counted
   separately, outside the repo totals. Tooling and docs beads add no
   production Rust lines.
7. Gates. `just gate` (`just lint "" windows`, all 15 steps, then `just test`)
   on every wave-1 bead and on the landing bead of each later wave; the
   pinned-bd real-bd run (`just real-bd`) where sc-composer-beads or bead CLI
   code changes. Wave 2: per bead only `cargo check -p <crate>` and `cargo test
   -p <crate>` (the workspace is not expected to compile between beads; the wave
   lands as one unit when its last bead passes). Wave 3: `just lint "" windows`
   and `just test`; maturin develop plus full pytest for wheel beads; `cargo
   xwin test --no-run` where cfg(windows) or path code changes.
8. Edges. Wave-2 beads wait for W1.1 (comp-phase-aa.4.1); every wave-3 bead
   waits for the last wave-2 bead. Cross-wave edges are added with `bd dep add`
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
