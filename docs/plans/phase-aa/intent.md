# Phase aa: intent (proposal, not poured)

Status: proposal by arch-comp, 2026-12-18. Nothing is planned in beads or
poured until Rand approves ADR-0029 and this outline. Then
`/hexide-bd-planning` runs (anchors, plan.toml, checks, plan review).

## Goal

One shared error value, `sc-error`, with each library declaring its errors once through `error_codes!` (ADR-0029), so error
handling is consistent across library, CLI and both wheels, and adding an
error touches one row.

## Waves

| Wave | Work | Modules | Gate |
|---|---|---|---|
| 1 | Phase-z follow-ups: comp-ciq8l (gates run `just lint "" windows`), comp-p2i9j (pinned-bd real-bd run before the landing PR), comp-gy4re (collector `id in ()` crash), comp-hnh2v.2 (re-vendor the sc-publish unlisted-dependency check, after sc-publish #277). Beside them: a draft `sc-error` and the beads prototype on `proto/sc-error`. | tooling, release, sc-composer-beads (proto only) | Prototype go/no-go (ADR-0029) |
| 2 | Create and publish `crates/sc-error`; convert sc-composer (collapse families and `ExtractError`, `public_path_display` as the single path rule) | sc-error, sc-composer | wave-end |
| 3 | Convert the libraries in parallel (flat layer, each depends only on sc-composer): beads (from the prototype), reports (gains `REPORT_*`), packs | sc-composer-beads, sc-compose-reports, sc-compose-packs | wave-end |
| 4 | Adapters: CLI `CLASS_EXIT`, error logging from `fields()`, wheel `CLASS_EXCEPTION` and `error_codes()`, `.pyi` parity test, remove hand-kept lists | sc-compose, bindings/python, bindings/sc-composer-beads-python | wave-end, phase-end with pinned-bd run and `just lint "" windows` |

Width: 4 / 1 / 3 / 3. Critical path: prototype, sc-composer, one library, its
adapter. Budgets: each crate's budget is lowered by its measured reduction at
wave close; the owner sets the numbers.

## Cross-repo follow-up (not blocking)

sc-observability adds `Logger::log_error(&sc_error::Error)` and takes over the
`sc-error` crate; then the CLI drops its own logging function. ATM adoption is
ATM's work.

## Out of scope

Message wording changes, new error codes other than reports, any other
reduction work.
