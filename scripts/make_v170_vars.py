#!/usr/bin/env python3
"""Create deterministic variable inputs for the v1.7.0 render corpus."""

import json
import re
from pathlib import Path


ROOT_IDENTIFIER = re.compile(r"\{\{\s*([A-Za-z_][A-Za-z0-9_]*)")


def main() -> int:
    repo_root = Path(__file__).resolve().parents[1]
    corpus = repo_root / "tests/fixtures/render-regressions/v170/corpus"
    written = 0

    for template in sorted(corpus.glob("*.j2")):
        identifiers = sorted(set(ROOT_IDENTIFIER.findall(template.read_text(encoding="utf-8"))))
        if not identifiers:
            continue

        vars_path = template.with_suffix(".vars.json")
        values = {name: f"{name}-value" for name in identifiers}
        try:
            with vars_path.open("x", encoding="utf-8", newline="\n") as output:
                json.dump(values, output, indent=2, sort_keys=True)
                output.write("\n")
        except FileExistsError as error:
            raise SystemExit(f"refusing to overwrite existing vars file: {vars_path}") from error
        written += 1

    print(f"wrote {written} vars files")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
