# Phase aa: intent (plan approved by Rand, 2026-12-18)

Status: anchors locked and plan approved by Rand, 2026-12-18. After the
prototype passes, arch-comp drafts the hexide errors-as-values record with
sc-error as its reference implementation (Rand: "yes").

## Goal

One shared error value, `sc-error`, with each library declaring its errors once through `error_codes!` (ADR-0029), so error
handling is consistent across library, CLI and both wheels, and adding an
error touches one row.

## Waves

| Wave | Work | Modules | Gate |
|---|---|---|---|
| 1 | Phase-z follow-ups: comp-ciq8l (gates run `just lint "" windows`), comp-p2i9j (pinned-bd real-bd run before the landing PR), comp-gy4re (collector `id in ()` crash), comp-hnh2v.2 (re-vendor the sc-publish unlisted-dependency check, after sc-publish #277). Beside them: the prototype on `proto/sc-error` (sc-error draft, sc-composer-beads conversion, a thin ten-row sc-composer slice, contract table). | tooling, release, sc-composer-beads (proto only) | Prototype go/no-go (ADR-0029): tests, pinned-bd real-bd, contract table, sc-error generic (ANC-009); lines reported, not a gate |
| 2 | Library conversion as one landing unit: capture the v1.9.0 contract table from base (w2_1), create `crates/sc-error` (w2_2), then sc-composer split by file ownership (public_path_display, codes.rs rows, extract, families and call sites, old-table removal), then sc-composer-beads, sc-compose-reports and sc-compose-packs (reports and packs declare no codes; they reuse composer constructors), then one "workspace compiles" bead (w2_11) that owns every compile-forced edit in sc-compose and both bindings and runs the workspace gates. | sc-error, sc-composer, sc-composer-beads, sc-compose-reports, sc-compose-packs, sc-compose and both bindings (compile-forced edits only) | per-bead `cargo check -p`/`cargo test -p`; workspace gates once, on w2_11, which lands the wave |
| 3 | Adapters: CLI `CLASS_EXIT` and error logging from `fields()`, wheel `CLASS_EXCEPTION`, `error_codes()` and `.pyi` parity test, beads wheel, version 1.10.0, then the cross-surface test and the contract-table assertion. | sc-compose, bindings/python, bindings/sc-composer-beads-python, release | wave-end; phase-end with pinned-bd run and `just lint "" windows` |

Width: 5 / 3 / 3. Critical path: prototype, contract capture, sc-error, the
sc-composer chain (path rule, rows, extract, call sites, removal), one
library, the workspace-compiles bead, the adapters, the version bump, the
cross-surface and contract-table test. Budgets: no per-bead estimates; each
bead measures and reports its sc-lint delta against its own base, the
`plan.toml` caps are the hard limit, and the wave-end judges each wave's net.
The `sc-error` cap is provisional (400); arch-comp resets it from the
prototype.

Contract: "unchanged" means unchanged assertions. Test sites that construct or
match removed variants are converted mechanically. Wave 2's first bead
captures the contract table from base (wire, class, exit, `--json` bytes
minus message, Python exception type, recovery arrays); wave 3's last bead
asserts it matches.

## Cross-repo follow-up (not blocking)

sc-observability adds `Logger::log_error(&sc_error::Error)` and takes over the
`sc-error` crate; then the CLI drops its own logging function. ATM adoption is
ATM's work.

## Error catalog for sc-docli (ADR-0029 D7)

Format agreed with doc-lead@docli (2026-12-18), recorded in ADR-0029 D7.
Delivered by bead W3.6: committed `docs/errors/<crate>.errors.json` from a
snapshot test, plus CLI and wheel overlays with typed `raised_by` links.

## Out of scope

Message wording changes, any new or renamed error code (reports and packs
declare none), any other reduction work.
