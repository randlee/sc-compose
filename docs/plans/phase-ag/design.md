# Phase ag: sc-error in its own repository

Author: arch-comp, 2026-12-27. Records: ADR-0029 D12. Approval: Rand Lee, 2026-12-27, "yes to all five, and go ahead with the
repo setup"; for the release list see issue #1360.

## 1. Goal

Rand, 2026-12-27: "I created https://github.com/randlee/sc-error to move the 2 sc-error crates so they can be independently
published. [...] move sc-error, install sc-publish on the new repo and publish sc-error crates".

After this phase `sc-error` and `sc-error-macros` are developed and released in randlee/sc-error, 0.2.1 is on crates.io from
there, and sc-compose uses that version like any other dependency.

## 2. Decisions by Rand

1. The new repository keeps the git history of both crates.
2. The first release from it is 0.2.1 (0.2.0 is on crates.io and cannot be used again). It has the name-clash fix, the guide
   clarifications and the catalog schema.
3. The new repository gets one CI workflow, `ci.yml`.
4. sc-compose stops publishing both crates (#1360).
5. The design rules of the crates move to `docs/adrs/0001-sc-error-design.md` there. ADR-0029 keeps how sc-compose uses them.

He also asked for git-flow with `main` and `develop`, immutable releases, and sc-lint in the new repository.

## 3. Done during planning

In randlee/sc-error: `develop` is the default branch; `main` and `develop` refuse force pushes and deletion; the environment
`crates-io` exists; immutable releases are on. Both sides of the move are written and tested on local scratch branches:

| Repository | Branch | Commit |
|---|---|---|
| sc-error | `scratch/phase-ag-move` | `21ddadd0f230ec2948230eb2d0519b2663ee2e69` |
| sc-compose | `scratch/phase-ag-switch` | `fc1dd6c3d81911ce47b3a84cf0d56a9fb85bea26` |

Results on macOS: new repository, 172 tests on Rust 1.101.0, 170 on 1.94.1, 34 schema tests, 11 sc-lint steps and the three
release-list checks pass. sc-compose with 0.2.1 linked from that branch: 2,154 Rust tests pass. Not run: CI in the new
repository, Linux and Windows, the publish, and the sc-compose Python wheel tests.

## 4. Wave 1: the new repository

Work is in randlee/sc-error, checkout `~/github/sc-error`, branch `wave/phase-ag-1` from `develop`. The dev merges the scratch
commit and gets CI green on three systems. The pull request lands with a merge commit: a squash would lose the history.

The tools look up branches in sc-compose, so two things differ in this wave:

- The cron cannot assign these beads. team-lead assigns each one, when it is ready, with the command below. The beads hold the
  worktree path.
- The close check looks for the commit in sc-compose. After the last commit and before `atm task close`, the dev brings it there:
  `git -C ~/github/sc-compose fetch --no-tags ../sc-error wave/phase-ag-1`. This creates no branch. The setting `external_repo`
  is not used, because `atm-bd queues` fails with it.

```sh
R=~/.local/share/atm-bd/venvs/hexide-bd-0.1.30/lib/python3.14/site-packages/hexide_bd/assets/references
B=<bead id>; WHO=<assignee>
bd update $B --assignee $WHO
T=$R/$(basename "$(bd show $B --json | jq -r '.[0].metadata.template')")
bd show $B --json | jq --arg r "$R" '.[0] | .metadata + {task_id: .id, assigned_by: "team-lead", templates: $r}' |
  atm task assign $WHO --task-id $B --template "$T" --vars -
```

In the sc-error worktree there is no beads database and no Hexide kit. So everybody runs `bd` with
`-C ~/github/sc-compose` and the `atm task` commands from `~/github/sc-compose`. The review covers the change after the imported
history. Its launch command replaces `review.py` and runs from the sc-error worktree:

```sh
~/.local/share/atm-bd/venvs/hexide-bd-0.1.30/bin/python -I -m hexide_bd.review_impl <assignment.xml>
```

A blocking finding is fixed in sc-error on `wave/phase-ag-1`, before the release: the fix bead blocks `release_0_2_1`. It does not
go to wave 2, which waits for the release. Other findings wait for a later sc-error version.

- The only production change is in `crates/sc-error-macros/src/parse.rs`: `with_locals` picks a variable name that no class, code
  constructor or other parameter of the row has.
- The document samples, the sample catalog and the schema tests move here from sc-compose.
- `cargo test` covers Rust; `crates/sc-error/tests/test_schemas.py` runs by its own path, because the sc-lint kit's
  `tests/test_toml_strings.py` runs the root `install.py`, which sc-publish replaces with its own.

## 5. Release 0.2.1

The release task first merges the wave 1 pull request. It starts after the wave 1 review, and publishes only when Rand says "publish". Rand first adds the repository secret `CARGO_REGISTRY_TOKEN`.
The order is `sc-error-macros`, then `sc-error`. The publish path is the installed sc-publish kit, `develop` to `main`.

## 6. Wave 2: sc-compose uses the published crates

Branch `wave/phase-ag-2`, after 0.2.1 is on crates.io. The dev merges the scratch commit and updates the lock file.

- Both crates, their boundary files, their tests and their release entries go. The release entries become recorded
  retirements that point at #1360.
- randlee/sc-error owns both schema files. `schemas/error-1.json` and `schemas/catalog-1.json` here are copies for the tests. An
  update of the sc-error dependency copies both from the `schema` directory of the new package. The wheel tests check the keys and
  the code text of real documents against the copy; the full check of documents against the schema is in sc-error.
- `docs/errors/sc-error.errors.json` records the linked version, so it changes with each sc-error update.

Nothing changes for users of sc-compose. It ships with the next sc-compose release; this phase releases no sc-compose version.

## 7. Not in this phase

`comp-22tvg` (exact generator version), `comp-r657h` (text of compile errors), a catalog flag for `#[detail]` parameters and an
`$id` in the document schema. They are additive and belong to the new repository.
