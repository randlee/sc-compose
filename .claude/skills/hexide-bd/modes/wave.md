# Hexide BD — wave mode

Routed from `../SKILL.md` (`/hexide-bd --lite` or `--swarm`). Roles, CLI check and rules are there.

## Wave Lifecycle

Bead briefs: `../../../references/dev-bead.md`; phase steps and landing: `../../../references/phase-lifecycle.md`; phase start/end: `../../hexide-bd-planning/references/start-and-transition.md`; release status: `../../../references/scripts-needed.md`.

1. **Plan.** Prepare single-module dev briefs (`../../../references/dev-bead.md`), within/between-module edges, a Hexide report bead and QA beads blocked by dev beads; modules may have several ordered beads.
2. **Wave start.** The phase must be started first (`start-and-transition.md`, step 6). Pour with `sc-compose bead pour --request <formula_name>.request.json --json` (`../../../references/pour-request.md`) from `.claude/skills/hexide-bd-lite/formulas/`, including `branch = scratch/phase-<x>-<wave>` (cron finds its worktree at assign time); Pour during the current wave (Q25). At freeze, cut and dispatch wave N+1 from the frozen head. "Yes, there should be a single coordinated final merge forward at freeze of wave-n to wave n+1. Hexide bd in general should encourage keeping all devs working, multiple merge forward can occur, but final must occur on freeze. Waves should be /sc-gh-stacked (on github) or stacked equivalently if not." (Rand) Freeze does not wait on CI; red wave-N CI becomes a wave-N+1 bead. At start the lead uses `/sc-git-worktree` to create a `/sc-gh-stack` layer on the pushed stack top, sets `base_commit`, and pushes the wave branch before dispatch. Open and link its PR after dev. Create worktrees in touched repositories; parallel worktrees follow `../../../references/parallel-work.md` rule 9.
At plan time preview `sc-compose bead preview-attach --request <formula_name>.request.json --json` with `hexide-wave-end.formula.toml.j2`, wave parent, `ref="wave_end"`, and phase, wave, qa, mode, reduce, base_commit, architect, phase_lead and report_bead; set frozen_commit when known. For quality and every previewed review step, expand `hexide-wave-end.relations.json` via `atm_bd.relations` with `review_step` and all wave `dev_beads`; combine the results in the attach request's `relations`. Workaround for randlee/sc-compose#1164 (atm-bd#226). Cron assigns each step with its formula's template: `dev-assignment.xml.j2` for dev/fix, `review-assignment.xml.j2` for wave review, `quality-wave-review-assignment.xml.j2` for QA, `architect-triage-assignment.xml.j2` for triage, `findings-audit-assignment.xml.j2` for the findings audit, `architect-final-review-assignment.xml.j2` for final architect review, `hexide-retrospective-assignment.xml.j2` for the hexide retrospective (`hexide_bd_repo`: the hexide-bd checkout whose beads DB takes process-improvement beads) and `land-assignment.xml.j2` for land actions and `hexide_wave_report`. Attach `hexide-phase-end.formula.toml.j2` with `waves` (wave numbers, e.g. `["1","2"]`; repour when fix-only waves are added) and `integration_branch` (its worktree serves every phase-end step), and pass the last wave's `hexide_wave_report` bead in `final_wave_beads` so it blocks LandStack; no next-wave bead waits on review, triage or report. Review, QA and triage pin the wave branch head at task start and record the SHA. Converge changed plans with `sc-compose bead repour --request <formula_name>.request.json --json`.
3. **Dev.** The cron closes finished parents bottom-up and assigns ready beads to their pour-set assignees under lead oversight and REQ-HXB-0001 (`../../../references/atm-bd-profile.md`). Commit and close per `../../../references/commits.md`; request missing lower-module items, never edit them (`../../../references/requests.md`).
4. **Hexide review.** Review the frozen head per ADR-HXB-0001; assign one reviewer/active vertical slice, scoped to developing boundaries. Require a cross-cutting reviewer for changed dependency edges, public ports or assigned larger scope. Reports are beads.
5. **QA.** Once after all wave work, never per bead; scope to wave, with full phase-end review. Apply ceremony screen and blast-radius triage to every QA's findings (`../../../references/qa-and-review.md`).
6. **Architect.** "hexide-bd phase-lead must alert the hexide-bd-architect when limit is hit" (Rand; limit: the crate's `sc-lint.toml` budget). After reviews, triage every finding per ADR-HXB-0001 and `../../../roles/hexide-bd-architect.md`; rule on requests and answer/escalate decision beads (`../../../references/decisions.md`). Carry the phase-wide removal table from `../../../references/removal-accounting.md.j2` across waves and include it in the phase-end report; retain landed/kept/obsolete/pending dispositions and their evidence.
7. **Next wave.** "devs keep working, critical review catches up w/ them. having dev sitting around while review and triage is a big waste of time." (Rand) Wave N+1 is dispatched at N's freeze (step 2); N's triage only adds fix beads to it. Next wave gets a fresh architect.

Declare **mvp-done** when QA fixes are verified; run Hexide and `hexide-bd-simplify` loops with QA spot checks and end-to-end tests. Then follow phase landing in `../../../references/phase-lifecycle.md`.

## Reports

`<reports>` = `<repo>-worktrees/hexide-report/phase-<x>/<report_dir>/phase-<x>/`. `report_dir` is the key of that name in `.hexide/config.toml` in the repository root; absent, `site/hexide`. The first report writer creates the report worktree if absent (`git worktree add <repo>-worktrees/hexide-report/phase-<x> --detach origin/develop`). Each report branch is cut from that worktree's current HEAD, so later reports keep every earlier unmerged wave. JSON sources and HTML are both committed, so the HTML can be redesigned from the same content.

- **hexide-review report** ("the phase-k hexide-review report" means every wave's page; "the phase-k wave-2 hexide-review report" one): `<reports>/hexide-wave-<n>-report.html`, one panel per hexide reviewer, the quality review and a final architect panel, rendered from `<reports>/wave-<n>/*.json` (`hexide_wave_review_<i>.json`, `quality_wave_review.json`, `architect.json`).
- **phase hexide report**: `<reports>/index.html`, headed by the phase PR (`pr_url` of phase-end step `create_pr`) and the summary `../../../references/hexide-phase-collect.py` writes to `phase.json` (what was delivered, lines, agent hours, wave times, Gantt, crate sizes, review signal), then the architect's critical evaluation of how hexide performed (`retrospective.json`) over every wave's architect panel.

Every source matches `../../../references/hexide-report.schema.json`. `../../../references/hexide-report-render.sh` renders one `hexide-wave-report.xhtml.j2` panel per JSON and wraps them with `hexide-wave-report.html.j2`. Wave-end step `hexide_wave_report` (lead, after triage) and phase-end step `hexide_retrospective` (architect, before LandPhase) commit both to a PR off `develop` into `develop` and record `pr_url` on the bead. Before rendering, the lead's `hexide_wave_report` sets each finding's `outcome` from its bead (`fixed <sha>` once its fix bead closes, else `declined`, `duplicate`, `decision` or `open`) and re-validates every wave JSON; it and LandStack are the check. Reports never hold up dev: wave N+1 dispatches at wave N's freeze.

## Convergence

Follow ADR-HXB-0001 for freeze, fix/QA pairs, convergence and finding links. Decline churn; seek fewer real bugs and shrinking code.

## Sub-Agent Orchestration

Swarm roster lifecycle is unbuilt; the lead starts/stops roster devs by hand. Lite uses the current team. Spawn reviewers and simplify agents with `run_in_background: true`. Reviewers cannot build while devs build.

| When | Agent | Input | Returns |
|---|---|---|---|
| ready dev bead | `hexide-bd-dev` as `<level>-<short>-<prefix>` | bead ID as ATM task ID | `dev-fixed.md.j2` or `dev-not-reproducible.md.j2` vars |
| every wave | `hexide-bd-reviewer` | worktree, scope, report bead, mode, base_commit, reduce | JSON: finding beads, counts |
| after mvp-done | `hexide-bd-simplify` | worktree, one module, report bead | JSON: proposal beads, lines removable |
| leftover fix | `hexide-bd-dev` | fix bead in module | `dev-fixed.md.j2` or `dev-not-reproducible.md.j2` vars |

Coordinate builds/tests one at a time per worktree. Own worktrees are allowed at greater processor cost.

