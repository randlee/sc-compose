#!/usr/bin/env python3
"""Capture the fixed v1.7.0 output corpus exactly once."""

import argparse
import hashlib
import json
import os
import subprocess
import tempfile
from pathlib import Path


V170_VERSION = "sc-compose 1.7.0"
V170_COMMIT = "f4fda4b9da1d515286152b86208917d6d2125407"


def run(
    binary: Path,
    root: Path,
    template: str,
    vars_file: str | None,
    output: Path | None = None,
    json_mode: bool = False,
) -> subprocess.CompletedProcess[bytes]:
    args = [str(binary), "render", "--mode", "file", "--root", str(root), "--file", template]
    if vars_file is not None:
        args.extend(["--var-file", vars_file])
    if output is not None:
        args.extend(["--output", str(output)])
    if json_mode:
        args.append("--json")

    home = root / "home"
    xdg = root / "xdg"
    home.mkdir(exist_ok=True)
    xdg.mkdir(exist_ok=True)
    env = {"PATH": os.environ.get("PATH", ""), "HOME": str(home), "XDG_CONFIG_HOME": str(xdg)}
    return subprocess.run(args, cwd=root, env=env, stdout=subprocess.PIPE, check=False)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    repo_root = Path(__file__).resolve().parents[1]
    fixture_root = repo_root / "tests/fixtures/render-regressions/v170"
    corpus = fixture_root / "corpus"
    golden = fixture_root / "golden"
    manifest_path = fixture_root / "manifest.json"

    golden.mkdir(parents=True, exist_ok=True)
    if any(golden.iterdir()) or manifest_path.exists():
        raise SystemExit(f"refusing to overwrite existing v1.7.0 goldens: {golden}")

    version = subprocess.run([str(binary), "--version"], stdout=subprocess.PIPE, check=False)
    if version.stdout.strip().decode("utf-8", errors="replace") != V170_VERSION:
        raise SystemExit(f"expected {V170_VERSION!r}, got {version.stdout!r}")

    cases = []
    for template_path in sorted(corpus.glob("*.j2")):
        case_id = template_path.name[:-3]
        origin_path = template_path.with_suffix(".origin")
        origin_parts = origin_path.read_text(encoding="utf-8").strip().rsplit(" ", 1)
        if len(origin_parts) != 2 or len(origin_parts[1]) != 64:
            raise SystemExit(f"invalid origin record: {origin_path}")
        origin, expected_sha = origin_parts
        template_bytes = template_path.read_bytes()
        actual_sha = hashlib.sha256(template_bytes).hexdigest()
        if actual_sha != expected_sha:
            raise SystemExit(f"corpus SHA mismatch for {case_id}: {actual_sha} != {expected_sha}")

        vars_path = template_path.with_suffix(".vars.json")
        vars_file = vars_path.name if vars_path.exists() else None
        with tempfile.TemporaryDirectory(prefix="sc-compose-v170-case-") as temp:
            root = Path(temp) / "root"
            root.mkdir()
            (root / template_path.name).write_bytes(template_bytes)
            if vars_file is not None:
                (root / vars_file).write_bytes(vars_path.read_bytes())

            result = run(binary, root, template_path.name, vars_file)
            code = None
            if result.returncode == 0:
                (golden / f"{case_id}.stdout").write_bytes(result.stdout)
                output_path = root / "out.txt"
                output_result = run(binary, root, template_path.name, vars_file, output=output_path)
                if output_result.returncode != 0 or not output_path.is_file():
                    raise SystemExit(f"v1.7.0 --output run failed for {case_id}: exit {output_result.returncode}")
                (golden / f"{case_id}.out").write_bytes(output_path.read_bytes())
            else:
                json_result = run(binary, root, template_path.name, vars_file, json_mode=True)
                if json_result.returncode != result.returncode:
                    raise SystemExit(f"v1.7.0 JSON exit changed for {case_id}: {json_result.returncode} != {result.returncode}")
                try:
                    payload = json.loads(json_result.stdout)
                    code = payload["diagnostics"][0]["code"]
                except (KeyError, IndexError, TypeError, json.JSONDecodeError) as error:
                    raise SystemExit(f"v1.7.0 JSON diagnostics missing for {case_id}") from error

            cases.append({"id": case_id, "origin": origin, "exit": result.returncode, "code": code})

    if not cases:
        raise SystemExit(f"no v1.7.0 corpus templates found in {corpus}")
    manifest = {
        "v170": {
            "version": V170_VERSION,
            "commit": V170_COMMIT,
            "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        },
        "cases": cases,
    }
    with manifest_path.open("x", encoding="utf-8", newline="\n") as output:
        json.dump(manifest, output, indent=2, sort_keys=True)
        output.write("\n")
    print(f"captured {len(cases)} v1.7.0 cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
