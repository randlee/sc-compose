"""Replay pinned JSON templates without modifying their source repositories."""
from __future__ import annotations

import json
import re
import subprocess
from pathlib import Path
from typing import Optional

from harness import Case, Result


def _render_oracle() -> callable:
    def check(result: Result) -> Optional[str]:
        if result.exit == 0:
            try:
                json.loads(result.stdout.decode("utf-8"))
            except (UnicodeError, ValueError) as error:
                return f"successful render did not produce JSON: {error}"
        elif result.stdout.strip():
            return "refused render printed a body"
        return None
    return check


def _placeholder_oracle(expect_success: bool) -> callable:
    def check(result: Result) -> Optional[str]:
        if expect_success:
            if result.exit != 0:
                return f"legacy quoted-placeholder render exited {result.exit}"
            try:
                envelope = json.loads(result.stdout.decode("utf-8"))
                value = json.loads(envelope["payload"]["body"])
            except (UnicodeError, ValueError) as error:
                return f"legacy render did not produce JSON: {error}"
            if value != {"value": 'a"b'}:
                return "legacy quoted-placeholder value changed"
            warning_count = sum(diagnostic.get("code") == "WARN_JSON_LEGACY_ESCAPE_MODE"
                                for diagnostic in envelope.get("diagnostics", []))
            if warning_count != 1:
                return "legacy mode did not emit exactly one deprecation diagnostic"
        elif result.exit == 0:
            return "auto mode did not refuse the quoted placeholder"
        else:
            try:
                envelope = json.loads(result.stdout.decode("utf-8"))
            except (UnicodeError, ValueError) as error:
                return f"auto refusal was not a JSON diagnostic: {error}"
            if envelope.get("payload", {}).get("body"):
                return "auto refusal printed a rendered body"
        return None
    return check


def cases(seed: int, count: int) -> list[Case]:
    """Return fixed quoted-placeholder compatibility cases."""
    del count
    template = '{"value": "{{ value }}"}'
    args = ["render", "--json", "--root", ".", "--file", "x.json.j2", "--var", 'value=a"b']
    return [
        Case(f"quoted-placeholder-auto-{seed}", {"x.json.j2": template}, args,
             baseline=False, oracle=_placeholder_oracle(False)),
        Case(f"quoted-placeholder-legacy-{seed}", {"x.json.j2": template},
             [*args, "--json-escape-mode", "legacy"], baseline=False,
             oracle=_placeholder_oracle(True)),
    ]


def cases_from_roots(seed: int, count: int, roots: list[dict]) -> list[Case]:
    """Build cases from pinned commits using git read operations only."""
    cases = globals()["cases"](seed, count)
    for root in roots:
        path = Path(root["path"])
        commit = root["commit"]
        checked = subprocess.run(["git", "-C", str(path), "rev-parse", "--verify", f"{commit}^{{commit}}"],
                                 capture_output=True, check=False)
        if checked.returncode != 0:
            is_repository = subprocess.run(["git", "-C", str(path), "rev-parse", "--git-dir"],
                                           capture_output=True, check=False).returncode == 0
            if not is_repository:
                continue
            raise ValueError(f"pinned corpus commit is unavailable for {root['name']}")
        listing = subprocess.run(["git", "-C", str(path), "ls-tree", "-r", "--name-only", commit],
                                 capture_output=True, text=True, check=True).stdout.splitlines()
        templates = [name for name in listing if re.search(r"\.json(?:\.j2)?$", name, re.IGNORECASE)
                     and name.lower().endswith(".j2")]
        for name in templates:
            content = subprocess.run(["git", "-C", str(path), "show", f"{commit}:{name}"],
                                     capture_output=True, check=True).stdout
            case_id = "corpus-" + re.sub(r"[^A-Za-z0-9_-]+", "-", f"{root['name']}-{name}").strip("-")
            cases.append(Case(case_id, {name: content},
                              ["render", "--root", ".", "--file", name],
                              baseline=True, oracle=_render_oracle()))
    return cases
