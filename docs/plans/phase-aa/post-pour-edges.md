# Phase aa post-pour edges

The wave formula (`hexide-wave.formula.toml.j2`) writes `needs` only to steps of its own pour (`needs = ["wave_pr", <item.needs>]`) and `hexide-wave.relations.json` is empty, so a need on a bead of another pour, or on a record bead (records are not in a pour), cannot be written in a request. Each such need is stated in the bead as `CROSS-WAVE NEED <id>` and added once after the pours with `bd dep add <blocked> <blocker>` (blocked depends on blocker). Ids are plan ids; resolve each to the poured bead through its `plan_id` metadata (`bd list --json`), and run the list once, after wave 3 is poured. In-pour edges are the `needs` of the requests and are not repeated here.

## The cross-wave table (the one list the phase lead checks with `bd dep list` before land_stack)

| Blocked | Blocker | Code consumed |
|---|---|---|
| w2_4 | w1_1 | `sc_error::{error_codes!, Error, Code}` and the workspace `sc-error` dependency line |
| w2_8a | w1_1 | the beads prototype (f67f1ef5 56f9dff9) has parent 2decea00, the sc-error tip that w1_1 lands |
| w2_12 | w1_1 | config rows use `error_codes!` |
| w2_13 | w1_2 | `crates/sc-compose/tests/error_contract.rs` reader and fixture, kept green |
| w3_6 | w2_13 | `crate::exit_codes::CLASS_EXIT` and the CLI crate |
| w3_6 | w2_14 | `exception_table::CLASS_EXCEPTION` and the compose wheel |
| w3_4 | w3_6 | step 7 of w3_4 recreates the `docs/errors/*.errors.json` files and runs the `committed_` tests that w3_6 writes (`bd dep add comp-8w1v3 comp-q6qpc`; w3_4 is off the critical path) |
| comp-phase-aa.15 | w2_8a | the record describes the beads codes |
| comp-phase-aa.15 | w2_13 | the record states the CLI class table and the request-parse exit 3 exception (not on the critical path) |
| comp-phase-aa.16 | w2_7 | the record describes the composer after the deletion |
| comp-phase-aa.17 | w2_8a | the record describes the beads error type |
| comp-phase-aa.18 | w2_10 | the record describes `PackError` |
| comp-phase-aa.19 | w2_7, w2_8a, w2_12 | the registry class column, beads rows and the config rows' test (not on the critical path) |
| comp-phase-aa.46 | w1_1, w2_12 | the sc-error and config entries |

Record beads do not block a code bead; there is no edge from w3_4 to comp-phase-aa.14: the version bump lands after .14 by landing sequence (requirements section 6 exception); w3_4 has the one edge to w3_6 above. The wave-end review checks that .14-.19 and .46 landed. w2_15 (comp-ueb4m.1) is in `wave-2.request.json` (its edges are its `needs`; each wave-2 review bead depends on it, as on every dev bead).

```
bd dep add <blocked> <blocker>    # one line per table row, after the pours
```
