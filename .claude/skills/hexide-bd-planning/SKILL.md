---
name: hexide-bd-planning
version: 0.1.2
description: Plan a Hexide phase as anchors, records, modules and wave beads; iterate until mechanical checks pass. Use for a new phase, "plan phase", "hexide planning", "write the plan", or planning to start hexide-bd.
requires:
  cli:
    - name: bd
      minimum_version: 1.3.0
    - name: git
    - name: gh
    - name: sc-compose
    - name: atm
    - name: atm-bd
---

# Hexide BD Planning

Invoke `/hexide-bd-planning [--lite|--swarm]`; default to the phase-file mode. Pass it to `/hexide-bd`.

A module is an owned crate, package, repository, dependency or dependant.

## Step 1 — Verify CLI Installation

```bash
for c in bd git gh sc-compose atm atm-bd; do command -v "$c" >/dev/null && echo "ok $c" || echo "MISSING $c"; done
bd version   # stop if older than 1.3.0
```

For a missing CLI or PATH entry, read `../../references/installation-and-troubleshooting.md`; require every CLI.

## Step 2 — Create the phase

Names and phase fields: `references/naming.md`; record lookup: `references/records.md`.

1. Create the phase epic in beads. Phase plan `docs/plans/phase-<x>/plan.toml` names `phase-lead` (task assigner), `architect`, `integration_branch`, `base` (default `develop`), `reduce` crates and targets, and review `ceiling` (default `aggressive`).
2. Create the plan branch and worktree off the trunk.
3. Create the integration branch and worktree off the trunk or the branch the user names.
4. Use sc-compose to render `.atm-bd/phase-<x>.toml` from `../../references/phase.toml.j2`; never hand-edit the generated file.

Wave-0 scratch build may start beside planning on integration; see `hexide-bd`.

## Step 3 — Intent and anchors

1. Write phase intent with the user.
2. Define anchors through user question-and-answer: one testable statement each, preserving the user's words verbatim.
3. Screen each anchor for quality; only the user locks it.

Use the project's anchoring skill if available.

## Step 4 — Iterate until the checks print nothing

Repeat until zero check lines and open findings:

1. Run checks per `references/plan-checks.md`: each line is `<file or bead>: <what is wrong>. Fix: <what to write>`.
2. Run independent plan reviewers (Agent Delegation); findings are beads. Screen pushes for new records as `hexide-bd-architect` step 3.
3. Split check lines and findings by module; dispatch one `hexide-bd-planner` per affected module with its fix list.
4. Repeat from 1.

Across rounds, planners write:

- **a. Records**: requirements and decisions using the project's record template, in each module's record folder.
- **b. Modules and responsibilities**: the named-layer record and each module's boundary file.
- **c. Beads**: phase → waves → dev, review and finding beads; the phase also holds the findings audit. Attribute deliverables to modules by label or assignee, not parent. Cut beads and pour the mandatory wave review per `../../references/hexide-sprint-plan-guidelines.md`; wave size and parallel work follow `../../references/parallel-work.md`. Each record/work bead has a brief; record briefs require covering every source obligation. Include delivered types/traits/method signatures as code, record ids and anchors. The architect labels each planned performance bead `hot-path:<NFR-id>` (ADR-HXB-0002; Rand 16:22). Edges run from beads needing another module's item to beads writing it. Set `base_commit` to the full 40-hex SHA (`git rev-parse HEAD`); pour per `references/start-and-transition.md`.

File decision-needed lines as phase decision beads; other modules continue.

## Step 5 — Transition

When checks exit 0, follow `references/start-and-transition.md`: merge plan to trunk, trunk to integration branch, then start `/hexide-bd` in the selected mode.

## Agent Delegation

Invoke agents through the Agent Runner (Task tool) in `agents/registry.yaml`.

| Operation | Agent | Returns |
|-----------|-------|---------|
| Fix one module's plan from its fix list | `hexide-bd-planner` | JSON: lines fixed, lines remaining, records and beads written, commit |
| Review the plan against the Hexide rules | `hexide-bd-reviewer` with `scope.kind: plan` | JSON: report bead, finding beads, counts |
| Review requirements, architecture and boundaries | the project's own requirement, architecture and boundary reviewers | findings as beads |

Run planners in parallel, at most four. Reviewers run in step 2 after the previous round's planners return, never beside them.

## Rules

- Only records and plan files from this skill land on trunk.
- Never edit checks, anchors or records to make a line disappear.
- Do not analyse without writing: a round changing no file and filing no bead fails; report it and stop.
- Do not ask the user what a record or anchor already decides.
