# Commits on a shared worktree

## Rules (owner, 29 Nov 2026)

1. Commit every dev contribution with its bead id to identify its work in history.
2. The wave architect owns the final commit; end with a clean, building worktree.
3. The architect decides each module leftover: commit, discard, or assign a fix agent.

## Why it is hard

One worktree shares one index and lock. Concurrent commits can hit the lock; plain commits include others' staged files.

## The dev commit (proposal)

The dev agent performs these bead steps:

1. Run the bead's module commands; all must pass.
2. Commit only module paths: `git commit --only -- <module path>`, ignoring others' staged files. Wait/retry on index lock.
3. Message first line: `<bead id>: <bead title>`; trailer: `Bead: <bead id>`.
4. Close the bead with its commit id, then the ATM task. The close hook verifies bead closure (`atm-bd-profile.md`).

Dispatch follows REQ-HXB-0001. Never commit outside-module edits; leave them as leftovers.

## The architect's final commit (proposal)

Covers unowned paths: workspace root files (Rust root manifest/lock, rewritten by any agent's build), boundary and CI files.

Before committing:

- every wave dev bead is closed with a commit id;
- list dirty paths, split into "owned by no module" and "inside module X, left by bead Y";
- the architect decides and records each leftover's disposition;
- the workspace builds and passes wave checks.

Then commit with the wave id; worktree status must print nothing. Intermediate dev commits need not build; the wave's final commit must.

## Builds

Concurrent builds contend for the build directory. Coordinate builds/tests one at a time per worktree, or give each agent a separate worktree or build directory at greater CPU/disk cost.
