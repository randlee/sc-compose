#!/usr/bin/env python3
"""Run the central fuzz suite against existing binaries without building them."""
from __future__ import annotations

import argparse
import hashlib
import importlib
import json
import math
import os
from pathlib import Path
import pkgutil
import subprocess
import sys

import harness
import probes

PROBES = ("shape", "template", "boundary", "differential", "beads", "corpus")


def modules() -> list[str]:
    return sorted(m.name for m in pkgutil.iter_modules(probes.__path__) if not m.name.startswith("_"))


def process_env(out: Path) -> dict:
    env = os.environ.copy()
    env.update(HOME=str(out), USERPROFILE=str(out), TMPDIR=str(out), TEMP=str(out), TMP=str(out))
    return env


def python_info(path: Path, timeout: float, out: Path) -> dict:
    code = 'import importlib.metadata as m, sc_compose; print(m.version("sc-compose"))'
    result = subprocess.run([str(path), "-I", "-c", code], cwd=out, env=process_env(out),
                            capture_output=True, text=True, timeout=timeout, check=False)
    if result.returncode != 0:
        lines = result.stderr.strip().splitlines()
        raise ValueError(f"--head-python cannot import sc_compose: {lines[-1] if lines else 'no diagnostic'}")
    return {"version": result.stdout.strip()}


def binary_info(path: Path, timeout: float, out: Path) -> dict:
    if not path.is_file() or not os.access(path, os.X_OK):
        raise ValueError(f"not an executable file: {path}")
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    version = subprocess.run([str(path), "--version"], cwd=out, env=process_env(out), capture_output=True, timeout=timeout, check=True)
    return {"sha256": digest.hexdigest(), "version": version.stdout.decode("utf-8", errors="replace").strip()}


def load_roots(path: Path) -> list[dict]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, list) or any(not isinstance(row, dict) or any(not isinstance(row.get(k), str) or not row[k] for k in ("name", "path", "commit")) for row in value):
        raise ValueError("roots must be a JSON list of name, path, commit objects")
    return value


def write_json(path: Path, value: dict) -> None:
    path.write_text(json.dumps(value, indent=2, ensure_ascii=True) + "\n", encoding="utf-8")


def not_run(name: str, reason: str) -> dict:
    return {"success": False, "data": {"correlation_id": f"{name}-probe", "cases_run": 0, "findings": [],
                                       "summary": {"confirmed_bugs": 0, "intentional_boundaries": 0, "inconclusive": 0, "void": 0, "skipped": 0, "candidates": 0},
                                       "status": "not run"}, "error": reason}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--head-cli", type=Path, required=True)
    parser.add_argument("--base-cli", type=Path, required=True)
    parser.add_argument("--head-python", type=Path)
    parser.add_argument("--seed", type=int, required=True)
    parser.add_argument("--cases", type=int, required=True)
    parser.add_argument("--probe", choices=(*PROBES, "all"), required=True)
    parser.add_argument("--roots", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--timeout", type=float, default=20.0)
    args = parser.parse_args(argv)
    if args.cases < 0 or not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("--cases must be nonnegative and --timeout positive and finite")
    try:
        head_path, base_path = args.head_cli.resolve(), args.base_cli.resolve()
        args.out.mkdir(parents=True, exist_ok=True)
        out = args.out.resolve()
        head_info = binary_info(head_path, args.timeout, out)
        base_info = binary_info(base_path, args.timeout, out)
        if args.head_python is not None and (not args.head_python.is_file() or not os.access(args.head_python, os.X_OK)):
            raise ValueError("--head-python must be an executable file")
        python_path = args.head_python.absolute() if args.head_python else None
        python_version = python_info(python_path, args.timeout, out) if python_path else None
        roots = load_roots(args.roots) if args.roots else None
        commit = subprocess.run(["git", "rev-parse", "HEAD"], cwd=Path(__file__).resolve().parents[2],
                                capture_output=True, text=True, check=True).stdout.strip()
        suite = {"commit": commit, "seed": args.seed, "cases": args.cases, "head": head_info, "base": base_info,
                 "head_python": python_version, "probes": {}}
        available = modules()
        selected = available if args.probe == "all" else [args.probe]
        if not selected:
            raise ValueError("no probe modules installed")
        head = harness.Target(head_path, out / "cases" / "head")
        base = harness.Target(base_path, out / "cases" / "base")
        head_python = harness.Target(python_path, out / "cases" / "python", True) if python_path else None
        exit_code = 0
        for name in selected:
            if name == "corpus" and roots is None:
                report = not_run(name, "--roots is required for the corpus probe")
                try:
                    module = importlib.import_module("probes.corpus")
                    fixed = harness.run_probe(name, module.fixed_cases(), args.seed, head, base,
                                              head_python, args.timeout)
                    report["data"]["fixed_oracles"] = fixed["data"]
                except Exception as error:
                    report = not_run(name, f"{type(error).__name__}: {error}")
            elif name not in available:
                report = not_run(name, "probe module is not installed")
            else:
                try:
                    module = importlib.import_module(f"probes.{name}")
                    cases = module.cases_from_roots(args.seed, args.cases, roots) if name == "corpus" else module.cases(args.seed, args.cases)
                    report = harness.run_probe(name, cases, args.seed, head, base, head_python, args.timeout)
                except Exception as error:
                    report = not_run(name, f"{type(error).__name__}: {error}")
            write_json(out / f"{name}.json", report)
            data = report["data"]
            fixed = data.get("fixed_oracles")
            suite["probes"][name] = {**data["summary"], "status": "ran" if report["success"] else "not run"}
            if fixed:
                suite["probes"][name]["fixed_oracles"] = fixed["summary"]
            candidates = data["summary"]["candidates"] + (fixed["summary"]["candidates"] if fixed else 0)
            if not report["success"] and not (fixed and args.probe == "all"):
                exit_code = 2
            elif candidates and exit_code == 0:
                exit_code = 1
        write_json(out / "suite.json", suite)
        return exit_code
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"fuzz suite: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
