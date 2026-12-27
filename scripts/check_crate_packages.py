#!/usr/bin/env python3
"""Build every crate this release will upload from its package, as crates.io users.

Cargo resolves the crates from one local registry overlay. A crate whose exact
version is already on crates.io is left out, because publication skips it too.
Cargo runs outside the checkout so no repository Cargo configuration applies.
"""
from __future__ import annotations

from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
STATUS = ROOT / ".github/scripts/release_artifacts.py"


def published(name: str, version: str) -> bool:
    url = f"https://crates.io/api/v1/crates/{name}/{version}"
    state = subprocess.run(
        [sys.executable, str(STATUS), "registry-status", "--url", url],
        check=True,
        text=True,
        stdout=subprocess.PIPE,
    ).stdout.strip()
    if state not in {"published", "absent"}:
        raise SystemExit(f"crates.io state for {name}@{version} is {state}")
    return state == "published"


def main() -> int:
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    release = workspace["workspace"]["package"]["version"]
    manifest = tomllib.loads((ROOT / "release/publish-artifacts.toml").read_text(encoding="utf-8"))
    crates = [
        crate["package"]
        for crate in manifest["crates"]
        if crate.get("publish", True) and not published(crate["package"], crate.get("version", release))
    ]
    if not crates:
        print("every crate version is already on crates.io")
        return 0
    selected = [argument for name in crates for argument in ("-p", name)]
    with tempfile.TemporaryDirectory() as outside:
        return subprocess.run(
            ["cargo", "package", "--locked", "--manifest-path", str(ROOT / "Cargo.toml"), *selected],
            cwd=outside,
            check=False,
        ).returncode


if __name__ == "__main__":
    raise SystemExit(main())
