"""Smoke-test the bundled benchmark report examples through sc-compose."""

import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]


def scalar_values(value):
    if isinstance(value, dict):
        for child in value.values():
            yield from scalar_values(child)
    elif isinstance(value, list):
        for child in value:
            yield from scalar_values(child)
    elif value is not None:
        yield str(value).lower() if isinstance(value, bool) else str(value)


class BenchmarkExampleSmokeTests(unittest.TestCase):
    def test_samples_render_and_include_every_sample_value(self):
        for name in ("benchmark-summary", "benchmark-run-report"):
            with self.subTest(example=name), tempfile.TemporaryDirectory() as tmp:
                sample_path = ROOT / "examples" / f"{name}.sample-vars.json"
                output_path = Path(tmp) / f"{name}.html"
                environment = os.environ.copy()
                environment["SC_COMPOSE_DATA_DIR"] = str(ROOT)
                result = subprocess.run(
                    [
                        "cargo",
                        "run",
                        "--quiet",
                        "-p",
                        "sc-compose",
                        "--",
                        "examples",
                        name,
                        "--var-file",
                        str(sample_path),
                        "--output",
                        str(output_path),
                        "--json",
                    ],
                    cwd=ROOT,
                    env=environment,
                    check=True,
                    stdout=subprocess.PIPE,
                    text=True,
                )
                self.assertEqual(json.loads(result.stdout)["diagnostics"], [])
                rendered = output_path.read_text()
                sample = json.loads(sample_path.read_text())

                self.assertIn("<html", rendered)
                self.assertIn("echarts.init", rendered)
                chart_data = re.search(
                    r'<script id="chart-data" type="application/json">(.*?)</script>',
                    rendered,
                    re.DOTALL,
                )
                self.assertIsNotNone(chart_data)
                self.assertEqual(json.loads(chart_data.group(1)), {"charts": sample["charts"]})

                subprocess.run(
                    [
                        "node",
                        str(ROOT / "tests/integration/benchmark_example_check.js"),
                        str(output_path),
                    ],
                    cwd=ROOT,
                    check=True,
                )

                without_vendor = re.sub(
                    r"<script>(.*?)</script>", "", rendered, count=1, flags=re.DOTALL
                )
                for value in scalar_values(sample):
                    with self.subTest(example=name, sample_value=value):
                        self.assertIn(value, without_vendor)


if __name__ == "__main__":
    unittest.main()
