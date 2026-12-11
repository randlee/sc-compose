# Hexide sprint plan guidelines

Read when cutting waves and beads. In hexide-bd a source "sprint" is a work bead. Wave and parallel-work rules live only in `parallel-work.md`; this file adds the cut and code-growth rules.

## Goal

Independent work: the shortest critical path with the fewest beads. Beads with disjoint owned paths run at the same time. A re-cut that adds beads without shortening the path or widening useful work is a regression.

## Cut from the boundary map

Before cutting, record every crate and boundary the phase changes, the contract change at each, and the dependency edges between them. On each wave bead set `phase`, `branch`, `worktree`, `module`, `paths`, `commands`, and `base_commit` metadata for the wave-end children to inherit. Cut from this map, never from the feature list.

1. **Contract** (short, first): signatures, types, schema, wire fields, error codes, boundary files, records, test doubles, contract tests and shared registry files. Skip when no contract changes.
2. **Boundary** (parallel): one bead per crate, implementing one side of a contract or consuming it against the test double. No stubs; behaviour reaching another crate is named under "Does not close" with the bead that closes it.
3. **Integration** (per feature, not per phase): composition wiring, end-to-end behaviour and user docs. Each feature-level criterion lives in exactly one.

- Cut by layer only when it creates parallel work; otherwise one bead with a recorded `vertical_rationale`. Disjoint features stay vertical.
- No thin beads: fold a pass-through edit into the adjacent bead.
- One owner per file. An edge names the type, method, schema object or wire field it waits for; "same file" is a split defect.
- Split a bead that mixes contract, boundary and integration work, or could close with a deliverable missing.

## Code growth

Plan the smallest code that meets the records.

- First ask whether the code needs to exist: a dependency, a lower layer or an unstated requirement each answer no.
- Each bead lists paths to delete, when any. Replaced code is deleted in the bead that replaces it.
- Surfaces are thin, one composition root wires the runtime, types crates hold types and ports, and tables are data.
- Every deliverable traces to a record. A plan adds a process artifact only with a named consumer, the observed defect it prevents and its retirement.
- Line budgets and counting: hexide's `docs/guidelines/code-growth.md` (Proposed, not approved).

## Mandatory wave review

Every wave, including fix waves, pours a `hexide-bd-reviewer` review bead; no mode or wave size waives it. It removes unnecessary growth: each finding carries `removes` (expected lines), or the report records no supported candidate. The architect triages every removal finding into a next-wave fix bead or a decline with its reason (ADR-HXB-0001).

## Sources

Fused from atm-bd-orchestration `plugins/atm-bd-orchestration/skills/atm-beads/resources/atm-beads-plan-guidelines.md` (main 2915271ee) and `skills/plan-hardening/sprint-planning-guidelines.md` (0e97058bc, history), and hexide `docs/guidelines/code-growth.md` (6cd8727).
