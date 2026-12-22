"""Exercise bead render requests with deterministic template inputs."""
from __future__ import annotations

import json
import random
import sys
from typing import Optional

from harness import Case, Result


def _request(template: str, output: str, variables: dict) -> str:
    return json.dumps({
        "schema": "sc-compose/beads/v1", "operation": "render",
        "working_directory": ".", "template": template,
        "rendered_formula": output, "compose_variables": variables,
        "formula_name": "fuzz", "bead_variables": {}, "bd_executable": None,
    }, ensure_ascii=False)


def _toml_oracle(output: str, expected: dict):
    def check(result: Result) -> Optional[str]:
        if result.exit != 0:
            return f"bead render exited {result.exit}"
        try:
            import tomllib
        except ImportError:
            return "TOML parser unavailable"
        try:
            parsed = tomllib.loads((result.directory / output).read_text(encoding="utf-8"))
        except (OSError, UnicodeError, ValueError) as error:
            return f"rendered TOML did not parse: {error}"
        for key, value in expected.items():
            if parsed.get(key) != value:
                return f"rendered TOML value {key!r} did not match input"
        return None
    return check


def _json_oracle(output: str, expected: dict):
    def check(result: Result) -> Optional[str]:
        if result.exit != 0:
            return f"bead render exited {result.exit}"
        try:
            parsed = json.loads((result.directory / output).read_text(encoding="utf-8"))
        except (OSError, UnicodeError, ValueError) as error:
            return f"rendered JSON did not parse: {error}"
        for key, value in expected.items():
            if parsed.get(key) != value:
                return f"rendered JSON value {key!r} did not match input"
        return None
    return check


def _case(case_id: str, template: str, source: str, variables: dict,
          expected: dict, suffix: str = "toml", candidate: bool = False) -> Case:
    output = f"out.formula.{suffix}"
    request = _request(template, output, variables)
    oracle = _json_oracle(output, expected) if suffix == "json" else _toml_oracle(output, expected)
    if candidate:
        original = oracle
        def candidate_oracle(result: Result) -> Optional[str]:
            reason = original(result)
            return f"known #1290 template behavior: {reason}" if reason else None
        oracle = candidate_oracle
    return Case(case_id, {template: source, "r.json": request},
                ["bead", "render", "--request", "@DIR/r.json", "--json"],
                baseline=False, oracle=oracle)


def cases(seed: int, count: int) -> list[Case]:
    if count < 0:
        raise ValueError("count must be nonnegative")
    result: list[Case] = []
    if sys.version_info >= (3, 11):
        result.extend([
            _case("toml-plain", "x.formula.toml.j2", 'formula = "{{ name }}"\n', {"name": "plain"}, {"formula": "plain"}),
            _case("toml-hostile-single", "x.formula.toml.j2", 'formula = "{{ value }}"\n', {"value": 'quote " slash \\ line\none\ttab'}, {"formula": 'quote " slash \\ line\none\ttab'}),
            _case("toml-hostile-multiline", "x.formula.toml.j2", 'description = """{{ value }}"""\n', {"value": "line one\nline two — 雪"}, {"description": "line one\nline two — 雪"}),
            _case("toml-block-set-candidate", "x.formula.toml.j2", '{% set value %}block value{% endset %}\nformula = "{{ value }}"\n', {}, {"formula": "block value"}, candidate=True),
            _case("toml-macro-candidate", "x.formula.toml.j2", '{% macro value() %}macro value{% endmacro %}\nformula = "{{ value() }}"\n', {}, {"formula": "macro value"}, candidate=True),
            _case("toml-tojson-candidate", "x.formula.toml.j2", 'value = {{ value|tojson }}\n', {"value": "json"}, {"value": "json"}, candidate=True),
            _case("toml-loop-list", "x.formula.toml.j2", '{% for item in items %}[[steps]]\nid = "{{ item }}"\n{% endfor %}', {"items": ["one", "two"]}, {"steps": [{"id": "one"}, {"id": "two"}]}),
        ])
    result.extend([
        _case("json-plain", "x.formula.json.j2", '{"value": "{{ value }}"}', {"value": "plain"}, {"value": "plain"}, "json"),
        _case("json-hostile", "x.formula.json.j2", '{"value": "{{ value }}"}', {"value": 'quote " slash \\\n雪'}, {"value": 'quote " slash \\\n雪'}, "json"),
    ])
    rng = random.Random(seed)
    alphabet = 'abcXYZ09 "\\\n\t雪é'
    for index in range(count):
        value = "".join(rng.choice(alphabet) for _ in range(rng.randint(1, 40)))
        result.append(_case(f"json-generated-{index:03d}", "x.formula.json.j2", '{"value": "{{ value }}"}', {"value": value}, {"value": value}, "json"))
    return result
