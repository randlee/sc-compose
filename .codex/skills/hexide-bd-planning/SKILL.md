---
name: hexide-bd-planning
version: 0.1.3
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

Run the CLI check in `.atm-bd/hexide-bd-base/resources/installation-and-troubleshooting.md`; require every CLI. Read `.sc/hexide/context.md`.

## Step 2 — Create the phase

Names and phase fields: `references/naming.md`; record lookup: `references/records.md`.

1. Create the phase epic and its stack ledger from `<harness>/skills/atm-beads/templates/plan-root.json.j2` and `stack-bead.json.j2` (render, `bd import`; hexide lands by branch, the ledger only satisfies atm-bd verify: randlee/atm-bd#432). Phase plan `docs/plans/phase-<x>/plan.toml` names `phase-lead` (task assigner), `architect`, `integration_branch`, `base` (default `develop`), `reduce` crates and targets, and review `ceiling` (default `aggressive`). Review mode per wave, Rand (15 Dec): "conservative is used on last round or two to allow phase to close.  aggressive on first round (possibly 2 when 3+ are planned)."; normal between.
2. The planner creates the plan branch and worktree off the trunk; at phase start the phase-lead creates the reports worktree `<repo>-worktrees/hexide-report/phase-<x>` (`--detach origin/develop`).
3. The planner creates the integration branch and worktree off the trunk or the branch the user names.
4. Supply the `required_variables` from `hexide-wave-end.formula.toml.j2` to every hexide-wave-end pour; `hexide_root` is the Hexide records checkout (README.md, docs/adrs/), distinct from project `records_root`. Use sc-compose to render `.atm-bd/phase-<x>.toml` from `<harness>/skills/hexide-bd-lite/references/phase.toml.j2`; never hand-edit the generated file.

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
- **c. Beads**: phase → waves → dev, review and finding beads; the phase also holds the findings audit. Attribute deliverables to modules by label or assignee, not parent. Before cutting a bead, apply `hexide-bd-architect`'s first check: name the need and the record or owner decision it comes from; with neither, cut nothing. Cut beads, including the Designed result for each fix or dev bead, and pour the mandatory wave review per `.atm-bd/hexide-bd-base/resources/hexide-sprint-plan-guidelines.md`; wave size and parallel work follow `.atm-bd/hexide-bd-base/resources/parallel-work.md`. Each record/work bead has a brief; record briefs require covering every source obligation. Include delivered types/traits/method signatures as code, record ids and anchors. The architect labels each planned performance bead `hot-path:<NFR-id>` (ADR-HXB-0002; Rand 16:22). Edges run from beads needing another module's item to beads writing it. Set `base_commit` to the full 40-hex SHA (`git rev-parse HEAD`); pour per `references/start-and-transition.md`.

File decision-needed lines as phase decision beads and bring them to the owner as `<what-must-be-decided>|<recommended>|<options>` (`hexide-bd-architect` step 6); other modules continue.

## Step 5 — Transition

When checks exit 0, follow `references/start-and-transition.md`: merge plan to trunk, trunk to integration branch, then start `/hexide-bd` in the selected mode.

## Agent Delegation

Invoke agents through the Agent Runner (Task tool) in `<harness>/agents/registry.yaml`.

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
