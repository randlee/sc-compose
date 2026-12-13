# Phase Z anchors — locked by Rand 2026-12-13 (ANC-001..ANC-009)

## ANC-001

> I don't want 'quirks', I want a product that works to spec and is easy to maintain and prove it works.

- Statement: No quirks: behavior is defined by the spec records; behavior no record requires is not preserved for its own sake.
- Check: every changed behavior cites the requirement, ADR or registry entry it satisfies; tests assert record behavior, not old output
- Scope: all crates

## ANC-002

> I want a product that works to spec and is easy to maintain and prove it works.

- Statement: Every behavior change is proven by a test of the spec that fails on the baseline and passes after.
- Check: each dev bead names a spec test; the test fails at base_commit and passes at the fix
- Scope: all crates

## ANC-003

> the cli should be a thin wrapper so the wheel has all features available the cli has.

- Statement: The CLI is a thin wrapper: business logic lives in the libraries.
- Check: crates/sc-compose contains only argument parsing, library calls and output formatting
- Scope: crates/sc-compose

## ANC-004

> I expect the wheel to be able to do everything the cli does + additional things.

- Statement: The Python wheel can do everything the CLI does, plus more.
- Check: a CLI-to-wheel feature matrix lists every CLI command and option with its wheel call and a parity test
- Scope: bindings/python, bindings/sc-composer-beads-python

## ANC-005

> a public function on an internal crate boundary is different on the controlled public api. i.e. cli, python wheel, public methods atm-core consume.

- Statement: Unrequested API changes are declined only on the controlled surface: CLI, Python wheels, and Rust items consumers such as atm-core use; pub items between internal crates are not API growth.
- Check: rulings cite the controlled-surface list in .sc/hexide/context.md
- Scope: all crates

## ANC-006

> I want a well thought through plan with clear documentation/rules backing decisions that remove duplicate code, duplicate information conflicting information.

- Statement: Decisions are backed by written records and rules that remove duplicate code, duplicate information and conflicting information.
- Check: each removal bead cites the record or rule it applies; no two records state the same fact
- Scope: records and all crates

## ANC-007

> Dev beads should be written well enough that any dev agent would do roughly the same final code.

- Statement: Dev beads are specified so that any dev agent would produce roughly the same final code.
- Check: each dev bead names files, functions, end state, spec test, allowed paths and expected line delta
- Scope: all dev beads

## ANC-008

> we need the fixes and the features requested w/ no unnecessary public api changed outside the requests. code simpler and cleaner than when we started.

- Statement: No unnecessary change; net-negative lines where possible; code ends simpler and cleaner than at the start.
- Check: phase-end production lines per crate at or below develop's, except planned moves; each simplification measured net-negative
- Scope: all crates

## ANC-009

> cleanup in the first wave, then fixes

- Statement: Cleanup is the first wave; fixes follow in later waves.
- Check: no fix bead is in wave 1.
- Scope: phase-z wave order
