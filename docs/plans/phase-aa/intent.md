# Phase aa: intent (proposal, not poured)

Status: proposal by arch-comp, 2026-12-18. Nothing is planned in beads or
poured until Rand approves ADR-0029 and this outline. Then
`/hexide-bd-planning` runs (anchors, plan.toml, checks, plan review).

## Goal

One error value per library with a constant code table (ADR-0029), so error
handling is consistent across library, CLI and both wheels, and adding an
error touches one row.

## Waves

| Wave | Work | Modules | Gate |
|---|---|---|---|
| 1 | Phase-z follow-ups: comp-ciq8l (gates run `just lint "" windows`), comp-p2i9j (pinned-bd real-bd run before the landing PR), comp-gy4re (collector `id in ()` crash), comp-hnh2v.2 (re-vendor the sc-publish unlisted-dependency check, after sc-publish #277). Beside them: the beads prototype on `proto/errtable-v2`. | tooling, release, sc-composer-beads (proto only) | Prototype go/no-go (ADR-0029) |
| 2 | sc-composer: `Code`, `CodeRow`, `ErrorClass`, generic `Error`, `codes.rs`; collapse families and `ExtractError`; `public_path_display` and `fill` as the single helpers | sc-composer | wave-end |
| 3 | Convert the libraries in parallel (flat layer, each depends only on sc-composer): beads (from the prototype), reports (gains `REPORT_*`), packs | sc-composer-beads, sc-compose-reports, sc-compose-packs | wave-end |
| 4 | Adapters: CLI `CLASS_EXIT`, wheel `CLASS_EXCEPTION` and `error_codes()`, `.pyi` parity test, remove hand-kept lists | sc-compose, bindings/python, bindings/sc-composer-beads-python | wave-end, phase-end with pinned-bd run and `just lint "" windows` |

Width: 4 / 1 / 3 / 3. Critical path: prototype, sc-composer, one library, its
adapter. Budgets: each crate's budget is lowered by its measured reduction at
wave close; the owner sets the numbers.

## Out of scope

Message wording changes, new error codes other than reports, any other
reduction work.
