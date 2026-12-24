"""Pin the Rust components needed by the consumer sc-lint workflow."""

from pathlib import Path
import json
import sys
import tomllib
import unittest

import yaml


ROOT = Path(__file__).resolve().parents[3]
WORKFLOW = ROOT / ".github/workflows/sc-compose-lint.yml"


class ScComposeLintToolchainTests(unittest.TestCase):
    def test_publish_uses_workspace_rust_toolchain(self) -> None:
        sys.path.insert(0, str(ROOT / ".github/scripts"))
        import go_release
        import rc_python_compatibility
        import release_manifest

        with (ROOT / "release/publish-artifacts.toml").open("rb") as source:
            manifest = tomllib.load(source)
        values = json.loads((ROOT / "release/sc-publish-install.json").read_text())
        self.assertEqual(values["project"]["rust_toolchain"], "1.101.0")
        self.assertEqual(release_manifest.manifest_rust_toolchain(manifest), "1.101.0")
        self.assertEqual(rc_python_compatibility.configuration(manifest)["rust_toolchain"], "1.101.0")
        self.assertTrue(all(row["rust_toolchain"] == "1.101.0" for row in go_release.configuration(manifest)))

    def test_pinned_toolchain_installs_fmt_and_clippy(self) -> None:
        workflow = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))
        steps = workflow["jobs"]["sc-lint"]["steps"]
        rust_toolchain = next(
            step for step in steps if step.get("uses") == "dtolnay/rust-toolchain@master"
        )

        self.assertEqual(rust_toolchain["with"]["toolchain"], "1.101.0")
        components = {
            component.strip()
            for component in rust_toolchain["with"]["components"].split(",")
        }
        self.assertTrue({"rustfmt", "clippy"}.issubset(components))


if __name__ == "__main__":
    unittest.main()
