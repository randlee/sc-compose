# Phase aa: intent

## Goal

One shared error value, `sc-error`, with each library declaring its errors once
through `error_codes!` (ADR-0029), so error handling is consistent across
library, CLI and both wheels, and adding an error touches one row.

## Waves

| Wave | Beads (needs) | Gate |
|---|---|---|
| 1 | w1_1 `just gate` recipe (comp-ciq8l); w1_2 `just real-bd` recipe (comp-p2i9j); w1_3 collector `id in ()` fix upstream (comp-gy4re); w1_4 re-vendor sc-publish unlisted-dependency check, after sc-publish #277 (comp-hnh2v.2); w1_5 prototype on `proto/sc-error` (needs none; never lands on integration); w1_6 docli 0.3.0 upgrade (doc-lead@docli request). No needs between wave-1 beads. | Prototype go/no-go: tests, pinned-bd real-bd, contract fixture, sc-error names nothing repo-specific (ANC-009); lines reported, not a gate |
| 2 | w2_1 contract fixture from base (none); w2_2 `crates/sc-error` (none); w2_3 `public_path_display` (none); w2_4 sc-composer `codes.rs` + detail types (w2_2, w2_3); w2_5 extract (w2_4); w2_6 families and call sites (w2_5); w2_7 old-table removal (w2_6); w2_8 sc-composer-beads (w2_7); w2_9 sc-compose-reports (w2_7); w2_10 sc-compose-packs (w2_7); w2_11 workspace compiles, wave gates (w2_8, w2_9, w2_10). One landing unit: w2_11 lands the wave. | w2_11: workspace gates, both wheels, pinned-bd real-bd, per-crate sc-lint run against plan.toml caps |
| 3 | w3_1 CLI `CLASS_EXIT` + fixture assertion (w2_11); w3_2 compose wheel `CLASS_EXCEPTION`, `error_codes()`, `.pyi` parity + fixture assertion (w2_11); w3_3 beads wheel + fixture assertion (w2_11); w3_4 version 1.10.0, no publish (none); w3_6 error catalog for docli (w3_1, w3_2, w3_3). | wave-end; phase-end with pinned-bd run and `just gate`; the last wave-3 bead to land runs the per-crate sc-lint run against plan.toml caps |

## Bead rules

Every bead's brief ends with "Bead rules: docs/plans/phase-aa/intent.md, Bead
rules (applies in full)." These rules apply to every bead unless it says
otherwise.

1. Sources. ADR-0029 as amended 2026-12-18, `anchors.json` and `plan.toml` in
   docs/plans/phase-aa on plan/next-errors; read them first (`git show
   plan/next-errors:<path>` if absent from your base). The wave-1 prototype is
   on `proto/sc-error` (`git show proto/sc-error:PROTOTYPE-REPORT.md`, `git show
   proto/sc-error:<path>`): reuse its code, do not redesign it. Base = the wave
   integration branch named in the bead's metadata at base_commit.
2. Error API. Per-row constructors from `error_codes!`; no
   `Error::new(code, Vec<String>)` at call sites outside sc-error tests. The
   only other entries are `Error::from_code(code, detail)` for a code chosen at
   run time (sites named in the beads) and `Error::uncoded(class, message)` for
   the v1.9.0 code-less render error. A code with several v1.9.0 messages has
   the row template `{detail}` and the call site passes `fill(CONST, ..)`.
   Reports and packs declare no codes or classes. Accessors are free
   functions; value-dependent hints travel as `RecoveryHints`; Class and Code
   compare by `ptr::eq`; `fill` never panics. A code raised by more than one
   family keeps v1.9.0's family class via `Error::with_class(self, Class)`
   set at the build site (arch-comp 2026-12-18). Constructors are the row
   name lower-cased with prefix kept (`err_config_parse`). Codes live at
   `<crate>::codes::<CONST>` and `<crate>::codes::ALL`, never glob-exported.
3. Contract. Unchanged versus v1.9.0: wire codes, class, exit status, `--json`
   field names/types/presence, Python exception types, recovery arrays,
   rendered template output and the bd command line; message wording is not
   contract. "Unchanged" means unchanged assertions: test sites that construct
   or match removed types are converted mechanically.
4. Evidence. A bead that adds new behaviour (wave-1 fixes, new tests for a new
   API) shows its new test failing on the base and passing after. A conversion
   bead shows its tests green before and after with assertions unchanged.
   Delete a test only when a named test covers the same behaviour.
5. Quality. No flaky tests (no sleeps, races or timing; bounded child
   processes, controlled inputs). No lint suppression (the one exception is a
   reasoned `allow` scoped to a generated item inside the sc-error macro). No
   golden regeneration. Private items made dead by the change are deleted in
   the same change. Each public type or accessor removed or changed gets one
   CHANGELOG.md Unreleased line naming its replacement. A bead does not edit
   CLAUDE.md. Never hand-edit installed or generated files
   (`.atm-bd/hexide-bd-lite/**`, `.claude/skills/**`, `plugins/sc-publish/**`);
   fix at the source repository and re-install.
6. Budget. No per-bead estimates or measurements. The plan.toml `[reduce]` caps
   are the hard limit. One per-crate sc-lint 0.8.9 run (`uvx -q --from
   sc-lint==0.8.9 python -m sc_lint.lint_line_counts --json`) checked against
   those caps runs on w2_11 and on the last wave-3 bead to land.
   `error_codes!` rows count; tests never count; sc-error is counted
   separately, outside the repo totals. Tooling and docs beads add no
   production Rust lines.
7. Gates. Wave 1: `just gate` (before w1_1 lands: `just lint "" windows`, all
   15 steps, then `cargo test --workspace`); the pinned-bd real-bd run where
   sc-composer-beads or bead CLI code changes. Wave 2: per bead only
   `cargo check -p <crate>` and `cargo test -p <crate>` (the workspace is not
   expected to compile between beads; the wave lands as one unit when w2_11
   passes); workspace gates run on w2_11 only. Wave 3: `just lint "" windows`
   and `just test`; maturin develop plus full pytest for wheel beads; `cargo
   xwin test --no-run` where cfg(windows) or path code changes.
8. Edges. Needs are the ones in the wave table. Cross-wave edges are added with
   `bd dep add` after the earlier wave pours.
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
