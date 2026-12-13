# Naming: what lands where

`<p>` = project bead prefix; `<x>` = phase letter/name; `<repo>` = repository directory.

Status: **existing** = sc-agent convention; **owner** = owner-stated; **proposal** = undecided.

| Thing | Name | Status |
|---|---|---|
| Phase epic | id `<p>-phase-<x>`, title `phase-<x>: <one line>` | existing |
| Plan branch / worktree | `plan/phase-<x>` / `<repo>-worktrees/plan/phase-<x>`, off trunk | owner |
| Integration branch / worktree | `integrate/phase-<x>` / `<repo>-worktrees/integrate/phase-<x>`, off trunk or planning's named branch | owner |
| Hexide plugin | `[plugin] profile = "hexide-bd-lite"` | owner (Rand Q35, 15:45) |
| Phase file | `.atm-bd/phase-<x>.toml`; fields: `../../../references/atm-bd-profile.md`; template: `../../../references/phase.toml.j2` | owner |
| Phase plan, intent, anchors | `docs/plans/phase-<x>/plan.toml`, `intent.md`, `anchors.json`, `anchors.md`; ids `ANC-nnn` | existing; plan.toml: owner |
| Records | `docs/<module>/requirements/`, `docs/<module>/adr/`; cross-module: `docs/requirements/`, `docs/adr/` | existing |
| Module boundaries | `boundaries/<module>/<module>.toml` | existing |
| Wave bead | Phase child containing its wave's dev, review and finding beads (ADR-HXB-0001) | proposal |
| Dev bead | Wave child; module identified by label or assignee (ADR-HXB-0001) | proposal |
| Parallel work | Coordinating parent and subtask children per `../../../references/parallel-work.md` rule 9 | owner |
| Fix and finder QA | Next-wave children, including fix-only waves; fix blocks QA (ADR-HXB-0001) | proposal |
| Hexide and quality-mgr review beads | Wave children blocked by that wave's dev beads (ADR-HXB-0001) | proposal |
| Finding bead | Child of discovering wave (ADR-HXB-0001) | proposal |
| Phase landing | LandStack → conservative phase review → findings audit and any integration fixes/re-review → LandPhase; `../../../references/phase-lifecycle.md` | owner |
| Report folder `<reports>` | `<repo>-worktrees/hexide-report/phase-<x>/<report_dir>/phase-<x>/`; `report_dir` from `.hexide/config.toml`, default `site/hexide`; `../../hexide-bd/SKILL.md` Reports | owner (Rand 6 Dec) |
| hexide-review report | `<reports>/hexide-wave-<n>-report.html`: a panel per hexide reviewer, the quality review and the architect, from `<reports>/wave-<n>/<step-id>.json` (`architect.json` for triage); wave-end step `hexide_wave_report` PRs both to `develop` | owner (Rand 6 Dec) |
| Phase hexide report | `<reports>/index.html`: the architect's critical evaluation of how hexide performed, from `<reports>/retrospective.json`; phase-end step `hexide_retrospective` | owner (Rand 6 Dec) |
| Wave-0 (scratch) branch | `scratch/phase-<x>`, first stack layer on integration branch | as run |
| Wave branch / worktree / formula | `.claude/skills/hexide-bd-lite/formulas/hexide-wave.formula.toml.j2`; `sc-compose bead pour --request <formula_name>.request.json --json`; `scratch/phase-<x>-<wave>`; `base_commit` = full 40-hex SHA (`git rev-parse HEAD`); one main worktree per wave and touched repo; parallel worktrees per `../../../references/parallel-work.md` rule 9 | owner (main worktrees); as run (name) |
| Wave architect | teammate `hex-arch-<wave>` | owner |
| Dev agent / dev bead assignee (set at pour) | `<level>-<short>-<prefix>`; e.g. `f-types-agt` = fast, module `sc-agent-types`, project bead prefix `agt`; level `f`, `n` or `h`; no wave | owner |
| Module short name | One `module:<short>` label per module (`sc-agent-types` = `types`) | owner (Rand Q35, 15:45) |
| Decision bead | Phase-bead child | owner (Rand Q35, 15:45) |
| ATM task id | Bead id | existing |
| Dev commit | First line `<bead id>: <bead title>`; trailer `Bead: <bead id>` | proposal |

## Phase file and close hook

Phase-file fields, mode selection and the close-hook target: `../../../references/atm-bd-profile.md`. Look up ADR-ABD-0001 through `records.md`.

Wave freeze, fix-only convergence and fix-to-finding `related` links: ADR-HXB-0001 and `../../../references/parallel-work.md`. Resolve record ids using `records.md`.
