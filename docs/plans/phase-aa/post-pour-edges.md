# Phase aa post-pour edges

The wave formula (`hexide-wave.formula.toml.j2`) writes `needs` only to steps of its own pour (`needs = ["wave_pr", <item.needs>]`) and `hexide-wave.relations.json` is empty, so a need on a bead of another pour cannot be written in a request. Each cross-wave need is stated in the bead as `CROSS-WAVE NEED <id>` and added once after the pours with `bd dep add <blocked> <blocker>` (blocked depends on blocker). Ids are plan ids; resolve each to the poured bead through its `plan_id` metadata (`bd list --json`), and run the list once, after wave 3 is poured.

## Cross-wave (dev bead to dev bead)

| Blocked | Blocker | Why |
|---|---|---|
| w2_3 | w1_1 | sc-error crate exists |
| w2_8a | w1_1 | the beads prototype (f67f1ef5 56f9dff9) has parent 2decea00, the sc-error tip that w1_1 lands |
| w2_12 | w1_1 | config rows use `error_codes!` |
| w2_11 | w1_2 | `tests/error_contract.rs` reader |
| w2_13 | w1_2 | `tests/error_contract.rs` reader |
| w3_3 | w2_11 | wave 2 landed as one unit |
| w3_4 | w2_11 | wave 2 landed as one unit |
| w3_6 | w2_11 | wave 2 landed as one unit (codes files, CLASS_EXIT and CLASS_EXCEPTION exist) |

Every wave-3 bead (w3_3, w3_4, w3_6) waits for w2_11, the last wave-2 bead. In-wave needs are written in the
requests, not here: wave 2 has w2_4 needing w2_8a and w2_13 needing w2_8b; wave 3 has w3_4 needing w3_3
and w3_6 (w3_4 lands last).

## Record amendments (each follows its code bead; the record beads are not in a pour)

| Blocked | Blocker |
|---|---|
| w3_4 | comp-phase-aa.14 (requirements section 6 exception; no code bead precedes it) |
| comp-phase-aa.15 | w2_8b, w2_13 |
| comp-phase-aa.16 | w2_7 |
| comp-phase-aa.17 | w2_8a |
| comp-phase-aa.18 | w2_10 |
| comp-phase-aa.19 | w2_7, w2_8a |
| comp-phase-aa.46 | w1_1, w2_12 |
| w2_11 | comp-phase-aa.15, comp-phase-aa.16, comp-phase-aa.17, comp-phase-aa.18, comp-phase-aa.19, comp-phase-aa.46 |

Beads .15-.19 and .46 are wave 2, so FR-23.10, the registry and the ADR-0021 edit land together and wave 2
lands as one unit; .14 is wave 3 and lands before w3_4.

## Landing (phase-end formula; `final_wave_beads` only covers the dev beads)

| Blocked | Blocker |
|---|---|
| comp-phase-aa.5 (land_stack) | w3_4, w3_6 (poured from `final_wave_beads`; verify present; w3_3 is blocked-by of w3_4) |
| comp-phase-aa.5 (land_stack) | the wave-3 `hexide_wave_report` bead |
| comp-phase-aa.5 (land_stack) | the wave-3 `quality_wave_review` bead |

Landing order after that is fixed by the phase-end formula: land_stack, phase review (.7), findings audit (.8), architect final review (.9), complete PR (.12).

## Commands

```
bd dep add <blocked> <blocker>    # one line per table row, after the pours
```
