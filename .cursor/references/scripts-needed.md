# Remaining work

The wheel ships `hexide_bd:PhaseProfile`, and its own close hook. The close-hook SSOT is `../diagrams/dev-fix-close.yaml`. Start/stop and module paths are in `atm-bd-profile.md`.

- LAND requires a recorded stack top and passing CI; the open-beads close gate is pending in atm-bd.
- Wave formulas ship in `.claude/skills/hexide-bd-lite/formulas/`; pour via sc-compose with branch, base_commit and mandatory review (`hexide-sprint-plan-guidelines.md`).
- Swarm lifecycle, harness ratio, pool and architect launch/stop remain unbuilt; the lead manages agents manually using the model source in `atm-bd-profile.md`.

## After a first test

| # | Piece | Does | Consumer |
|---|---|---|---|
| L1 | Plan checks | Implement `hexide-bd-planning/references/plan-checks.md` checks | `hexide-bd-planning`, step 4 |
| L2 | Request helper | Create lower-module request bead, follow-up bead and edge; refuse non-lower target | `hexide-bd-dev`, step 5 |
| L3 | Final-commit check | Split dirty paths by owner; check build and clean after architect's calls | `hexide-bd-architect`, step 7 |
| L4 | Build queue | Enforce one build or test at a time per worktree | `hexide-bd-dev` |
| L5 | Architect start | Launch `hex-arch-<wave>`; on restart point it at in-progress wave | planner, lead |

## Dropped since the first draft

- No separate proof-of-completion script: dev close steps plus hook cover it.
- No module map file: identify module by label or assignee; paths and commands live in bead.
- Accepted guideline deviations: existing public names stay (A11); architect uses Basic envelope (A12); Step 1 uses PATH checks with fallback details in installation-and-troubleshooting.md (A9). Lite shares swarm's installation reference.
- Live install/start/stop verification remains in hxd-ajm.10.
