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
| sc-error | `scratch/phase-ag-move` | `6d91f5e935dc1f464a488483d4327fba16aabb34` |
| sc-compose | `scratch/phase-ag-switch` | `fc1dd6c3d81911ce47b3a84cf0d56a9fb85bea26` |

Results on macOS: new repository, 172 tests on Rust 1.101.0, 170 on 1.94.1, 34 schema tests, 11 sc-lint steps and the three
release-list checks pass. sc-compose with 0.2.1 linked from that branch: 2,154 Rust tests pass. Not run: CI in the new
repository, Linux and Windows, the publish, and the sc-compose Python wheel tests.

## 4. Wave 1: the new repository

Work is in randlee/sc-error, checkout `~/github/sc-error`, branch `wave/phase-ag-1` from `develop`. The dev merges the scratch
commit and gets CI green on three systems. The pull request lands with a merge commit: a squash would lose the history.

- The only production change is in `crates/sc-error-macros/src/parse.rs`: `with_locals` picks a variable name that no class, code
  constructor or other parameter of the row has.
- The document samples, the sample catalog and the schema tests move here from sc-compose.
- `cargo test` covers Rust; `crates/sc-error/tests/test_schemas.py` runs by its own path, because the sc-lint kit's
  `tests/test_toml_strings.py` runs the root `install.py`, which sc-publish replaces with its own.

## 5. Release 0.2.1

After the wave 1 review, and only when Rand says "publish". Rand first adds the repository secret `CARGO_REGISTRY_TOKEN`.
The order is `sc-error-macros`, then `sc-error`. The publish path is the installed sc-publish kit, `develop` to `main`.

## 6. Wave 2: sc-compose uses the published crates

Branch `wave/phase-ag-2`, after 0.2.1 is on crates.io. The dev merges the scratch commit and updates the lock file.

- Both crates, their boundary files, their tests and their release entries go. The release entries become recorded
  retirements that point at #1360.
- `schemas/error-1.json` is a copy for the Beads and wheel tests. They check real documents against it, so a changed document
  fails there. `schemas/catalog-1.json` stays for the documentation checks.
- `docs/errors/sc-error.errors.json` records the linked version, so it changes with each sc-error update.

Nothing changes for users of sc-compose. It ships with the next sc-compose release; this phase releases no sc-compose version.

## 7. Not in this phase

`comp-22tvg` (exact generator version), `comp-r657h` (text of compile errors), a catalog flag for `#[detail]` parameters and an
`$id` in the document schema. They are additive and belong to the new repository.
