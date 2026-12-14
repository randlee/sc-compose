"""Phase-Z extraction diagnostics retain CLI/wheel code parity."""
from __future__ import annotations

import json
from pathlib import Path

import pytest
import sc_compose

from _cli import cli_run


@pytest.mark.parametrize(
    "format,template,rendered,code",
    [
        ("yaml", 'value: "{{ value }}"', "value: 7", "ERR_EXTRACT_YAML_SHAPE_MISMATCH"),
        ("raw", "Hello {{ name }}", "Goodbye Ada", "ERR_EXTRACT_RAW_STATIC_MISMATCH"),
        ("json", '{"value":"{{ first }}{{ second }}"}', '{"value":"AB"}', "ERR_EXTRACT_AMBIGUOUS"),
        ("yaml", 'value: "{{ first }}{{ second }}"', "value: AB", "ERR_EXTRACT_AMBIGUOUS"),
        ("toml", 'value = "{{ first }}{{ second }}"', 'value = "AB"', "ERR_EXTRACT_AMBIGUOUS"),
    ],
)
def test_extraction_refusal_code_matches_cli(
    tmp_path: Path, sc_compose_cli: Path,
    format: str, template: str, rendered: str, code: str,
) -> None:
    source = tmp_path / "template"
    result = tmp_path / "rendered"
    source.write_text(template, encoding="utf-8")
    result.write_text(rendered, encoding="utf-8")
    cli = cli_run(sc_compose_cli, "extract", str(source), str(result), "--format", format, "--json")
    assert cli.returncode == 2, cli.stdout + cli.stderr
    with pytest.raises(sc_compose.ScConfigError) as caught:
        sc_compose.extract_variables(template, rendered, format=format)
    assert caught.value.code == json.loads(cli.stdout)["diagnostics"][0]["code"] == code


def test_registered_raw_static_code_is_exposed() -> None:
    assert sc_compose.DiagnosticCode.ERR_EXTRACT_RAW_STATIC_MISMATCH == "ERR_EXTRACT_RAW_STATIC_MISMATCH"
