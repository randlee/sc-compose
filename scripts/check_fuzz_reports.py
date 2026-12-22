#!/usr/bin/env python3
"""Fail while a fuzz report is not merged to its base branch.

A report counts as unmerged when a worktree of this repository or a branch on
origin has a site/reports/<stem>-fuzz-report.html that is on neither
origin/develop nor an origin/integrate/* branch.
Release preflight sees the pushed branches; a local run also sees worktrees.
"""

import subprocess
import sys
from pathlib import Path

BASES = ("refs/remotes/origin/develop", "refs/remotes/origin/integrate/")
REPORTS = "site/reports"
SUFFIX = "-fuzz-report.html"


def git(root, *args):
    return subprocess.run(["git", *args], cwd=root, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def committed(root, ref):
    return {Path(line).name for line in git(root, "ls-tree", "--name-only", ref, f"{REPORTS}/").splitlines()
            if line.endswith(SUFFIX)}


def refs(root, *patterns):
    return git(root, "for-each-ref", "--format=%(refname)", *patterns).splitlines()


def unmerged(root):
    """(place, report file name) for each report that no base branch has."""
    merged = set().union(*(committed(root, ref) for ref in refs(root, *BASES)))
    found = []
    for line in git(root, "worktree", "list", "--porcelain").splitlines():
        if line.startswith("worktree "):
            worktree = line[len("worktree "):]
            found += [(worktree, path.name) for path in (Path(worktree) / REPORTS).glob(f"*{SUFFIX}")]
    for ref in refs(root, "refs/remotes/origin"):
        found += [(ref, name) for name in committed(root, ref)]
    return sorted((place, name) for place, name in found if name not in merged)


def main(root="."):
    missing = unmerged(root)
    for place, name in missing:
        print(f"fuzz report not merged to its base branch: {name[:-len('.html')]} in {place}", file=sys.stderr)
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
