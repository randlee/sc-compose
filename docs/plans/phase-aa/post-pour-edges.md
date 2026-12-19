# Phase aa post-pour edges

The wave formula (`hexide-wave.formula.toml.j2`) writes `needs` only to steps of its own pour (`needs = ["wave_pr", <item.needs>]`) and `hexide-wave.relations.json` is empty, so a need on a bead of another pour cannot be written in a request. Each cross-wave need is stated in the bead as `CROSS-WAVE NEED <id>` and added once after the pours with `bd dep add <blocked> <blocker>` (blocked depends on blocker). Ids are plan ids; resolve each to the poured bead through its `plan_id` metadata (`bd list --json`), and run the list once, after wave 3 is poured.

## Cross-wave (dev bead to dev bead)

| Blocked | Blocker | Why |
|---|---|---|
| w2_3 | w1_1 | sc-error crate exists |
| w2_8a | w1_1 | beads prototype is based on sc-error 0e085661 |
| w2_12 | w1_1 | config rows use `error_codes!` |
| w2_11 | w1_2 | `tests/error_contract.rs` reader |
| w2_13 | w1_2 | `tests/error_contract.rs` reader |
| w3_2 | w2_14 | python wheel compiles |
| w3_3 | w2_8a | beads prototype picked |
| w3_6 | w2_13 | CLASS_EXIT exists |
| w3_6 | w2_14 | CLASS_EXCEPTION exists |

## Record amendments (each follows its code bead, same PR or the next landing)

| Blocked | Blocker |
|---|---|
| comp-phase-aa.14 | w3_4 |
| comp-phase-aa.15 | w2_8z |
| comp-phase-aa.16 | w2_7 |
| comp-phase-aa.17 | w3_3 |
| comp-phase-aa.18 | w2_10 |
| comp-phase-aa.19 | w2_7 |

## Landing (phase-end formula; `final_wave_beads` only covers the dev beads)

| Blocked | Blocker |
|---|---|
| comp-phase-aa.5 (land_stack) | w3_4, w3_6 (poured from `final_wave_beads`; verify present) |
| comp-phase-aa.5 (land_stack) | the wave-3 `hexide_wave_report` bead |
| comp-phase-aa.5 (land_stack) | the wave-3 `quality_wave_review` bead |

Landing order after that is fixed by the phase-end formula: land_stack, phase review (.7), findings audit (.8), architect final review (.9), complete PR (.12).

## Commands

```
bd dep add <blocked> <blocker>    # one line per table row, after the pours
```
