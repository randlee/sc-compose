"""Controlled subprocess tests for the crate package preflight."""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).parents[1] / "check_crate_packages.py"


class CheckCratePackagesTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name) / "checkout"
        self.root.mkdir()
        script = self.root / "scripts" / "check_crate_packages.py"
        script.parent.mkdir()
        shutil.copyfile(SCRIPT, script)
        (self.root / "Cargo.toml").write_text(
            '[workspace.package]\nversion = "1.2.3"\n', encoding="utf-8"
        )
        (self.root / "release").mkdir()
        (self.root / "release/publish-artifacts.toml").write_text(
            """schema_version = 1
[[crates]]
package = "published-crate"
publish = true
[[crates]]
package = "missing-crate"
publish = true
version = "2.0.0"
[[crates]]
package = "private-crate"
publish = false
""",
            encoding="utf-8",
        )
        status = self.root / ".github/scripts/release_artifacts.py"
        status.parent.mkdir(parents=True)
        status.write_text(
            "import json, os, sys\n"
            "url = sys.argv[sys.argv.index('--url') + 1]\n"
            "name, version = url.rsplit('/', 2)[-2:]\n"
            "print(json.loads(os.environ['REGISTRY_STATES'])[f'{name}@{version}'])\n",
            encoding="utf-8",
        )
        self.bin = Path(self.temporary.name) / "bin"
        self.bin.mkdir()
        self.cargo_record = Path(self.temporary.name) / "cargo.json"
        cargo_python = self.bin / "cargo_stub.py"
        cargo_python.write_text(
            "import json, os, pathlib, sys\n"
            "pathlib.Path(os.environ['CARGO_RECORD']).write_text(json.dumps({"
            "'cwd': os.getcwd(), 'args': sys.argv[1:]}))\n"
            "raise SystemExit(int(os.environ.get('CARGO_EXIT', '0')))\n",
            encoding="utf-8",
        )
        if os.name == "nt":
            cargo = self.bin / "cargo.cmd"
            cargo.write_text(
                f'@"{sys.executable}" "{cargo_python}" %*\r\n', encoding="utf-8"
            )
        else:
            cargo = self.bin / "cargo"
            cargo.write_text(
                f'#!/bin/sh\nexec "{sys.executable}" "{cargo_python}" "$@"\n',
                encoding="utf-8",
            )
            cargo.chmod(0o755)

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def run_check(self, states: dict[str, str], *, cargo_exit: int = 0) -> subprocess.CompletedProcess[str]:
        env = os.environ.copy()
        env["PATH"] = str(self.bin) + os.pathsep + env.get("PATH", "")
        env["REGISTRY_STATES"] = json.dumps(states)
        env["CARGO_RECORD"] = str(self.cargo_record)
        env["CARGO_EXIT"] = str(cargo_exit)
        return subprocess.run(
            [sys.executable, str(self.root / "scripts/check_crate_packages.py")],
            cwd=self.root,
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )

    def test_only_unpublished_crates_are_packaged_from_outside_checkout(self) -> None:
        result = self.run_check(
            {"published-crate@1.2.3": "published", "missing-crate@2.0.0": "absent"}
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        invocation = json.loads(self.cargo_record.read_text(encoding="utf-8"))
        self.assertNotEqual(Path(invocation["cwd"]).resolve(), self.root.resolve())
        self.assertEqual(
            invocation["args"],
            [
                "package",
                "--locked",
                "--manifest-path",
                str((self.root / "Cargo.toml").resolve()),
                "-p",
                "missing-crate",
            ],
        )

    def test_indeterminate_registry_state_stops_before_cargo(self) -> None:
        result = self.run_check(
            {"published-crate@1.2.3": "indeterminate", "missing-crate@2.0.0": "absent"}
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("crates.io state for published-crate@1.2.3 is indeterminate", result.stderr)
        self.assertFalse(self.cargo_record.exists())

    def test_all_published_crates_skip_cargo(self) -> None:
        result = self.run_check(
            {"published-crate@1.2.3": "published", "missing-crate@2.0.0": "published"}
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("every crate version is already on crates.io", result.stdout)
        self.assertFalse(self.cargo_record.exists())

    def test_cargo_exit_code_is_returned(self) -> None:
        result = self.run_check(
            {"published-crate@1.2.3": "published", "missing-crate@2.0.0": "absent"},
            cargo_exit=7,
        )
        self.assertEqual(result.returncode, 7, result.stderr)


if __name__ == "__main__":
    unittest.main()
