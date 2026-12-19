# Phase aa post-pour edges

The wave formula (`hexide-wave.formula.toml.j2`) writes `needs` only to steps of its own pour (`needs = ["wave_pr", <item.needs>]`) and `hexide-wave.relations.json` is empty, so a need on a bead of another pour cannot be written in a request. Each cross-wave need is stated in the bead as `CROSS-WAVE NEED <id>` and added once after the pours with `bd dep add <blocked> <blocker>` (blocked depends on blocker). Ids are plan ids; resolve each to the poured bead through its `plan_id` metadata (`bd list --json`), and run the list once, after wave 3 is poured.

## Cross-wave (dev bead to dev bead): the one list the phase lead checks (`bd dep list`) before land_stack

Each row is an edge the pour cannot write (the bead of the other pour is not in the request). The `needs` arrays of the requests
carry the in-pour edges; prose `CROSS-WAVE NEED` lines in the beads and this table agree.

| Blocked | Blocker | Code consumed |
|---|---|---|
| w2_4 | w1_1 | `sc_error::{error_codes!, Error, Code}` and the workspace `sc-error` dependency line |
| w2_8a | w1_1 | the beads prototype (f67f1ef5 56f9dff9) has parent 2decea00, the sc-error tip that w1_1 lands |
| w2_12 | w1_1 | config rows use `error_codes!` |
| w2_13 | w1_2 | `crates/sc-compose/tests/error_contract.rs` reader and fixture, kept green |
| w3_6 | w2_13 | `crate::exit_codes::CLASS_EXIT` and the CLI crate |
| w3_6 | w2_14 | `exception_table::CLASS_EXCEPTION` and the compose wheel |

In-pour needs (written in the requests, not here): wave 2: w2_5 and its subtasks need w2_4; w2_7 needs w2_5; w2_8a needs w2_4 and
w2_5; w2_9 and w2_10 need w2_5; w2_13 needs w2_8a, w2_9, w2_10, w2_12; w2_14 needs w2_9, w2_10, w2_12; w2_15 (the wave-2 landing checks, one owner) needs w2_13, w2_14 and w2_7 (the tree after the deletion: no `DiagnosticCode`, `ErrorClass` or family type remains in sc-composer, so `cargo check --workspace` proves it); wave 3: w3_4 needs w3_6.
w3_4 also needs record bead comp-phase-aa.14 (below). Scope decision comp-phase-aa.3 is closed (Rand 2026-12-19): no gating edge.

w2_15 (comp-ueb4m.1) is the top layer of the wave-2 stack and leaves it green (intent.md Green point); it is in `wave-2.request.json`, and the poured bead was created from that entry with `bd create`, so a re-pour creates it identically. Its edges are `wave_pr`, w2_13, w2_14 and w2_7, and each wave-2 review bead (`hexide-wave-review` per crate and `quality-wave-review`) depends on it, as on every dev bead; the same edges are in the request.

## Record amendments (each follows its code bead; the record beads are not in a pour)

| Blocked | Blocker |
|---|---|
| w3_4 | comp-phase-aa.14 (requirements section 6 exception; no code bead precedes it) |
| comp-phase-aa.15 | w2_8a |
| comp-phase-aa.16 | w2_7 |
| comp-phase-aa.17 | w2_8a |
| comp-phase-aa.18 | w2_10 |
| comp-phase-aa.19 | w2_7, w2_8a |
| comp-phase-aa.46 | w1_1, w2_12 |

Record beads do not block a code bead; the wave-end review checks that .15-.19 and .46 landed. Beads .15-.19 and .46 are wave 2, so FR-23.10,
the registry and the ADR-0021 edit land together and wave 2 lands as one unit; .14 is wave 3 and lands before w3_4.

## Landing (phase-end formula; `final_wave_beads` only covers the dev beads)

| Blocked | Blocker |
|---|---|
| comp-phase-aa.5 (land_stack) | w3_4, w3_6 (poured from `final_wave_beads`; verify present; w3_6 is blocked-by of w3_4) |
| comp-phase-aa.5 (land_stack) | the wave-3 `hexide_wave_report` bead |
| comp-phase-aa.5 (land_stack) | the wave-3 `quality_wave_review` bead |

Landing order after that is fixed by the phase-end formula: land_stack, phase review (.7), findings audit (.8), architect final review (.9), complete PR (.12).

## Commands

```
bd dep add <blocked> <blocker>    # one line per table row, after the pours
```
