"""PT-008: the additive wheel entry applies the CLI all-pass contract."""
from __future__ import annotations

import inspect
import json
from pathlib import Path
from types import MappingProxyType

import pytest
import sc_compose

from _cli import cli_run


def request(root: Path, name: str) -> sc_compose.ComposeRequest:
    return sc_compose.ComposeRequest(root=root, mode=sc_compose.ComposeMode.file(name))


def test_exact_count_refusal_matches_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "stacked.j2").write_text("---\npass: 2\n---\n---\npass: 1\n---\nhello", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "render", "--all", "--mode", "file", "--root", str(tmp_path), "--file", "stacked.j2", "--pass", "2", "--var", "name=Ada", "--json")
    assert cli.returncode == 3, cli.stdout + cli.stderr
    with pytest.raises(sc_compose.ScConfigError) as caught:
        sc_compose.compose_multi_pass(request(tmp_path, "stacked.j2"), passes=({"name": "Ada"},))
    assert caught.value.code == json.loads(cli.stdout)["diagnostics"][0]["code"] == "ERR_CONFIG_PARSE"


def test_single_pass_warning_matches_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "single.j2").write_text("---\nrequired_variables: [name]\n---\nhello {{ name }}", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "render", "--all", "--mode", "file", "--root", str(tmp_path), "--file", "single.j2", "--pass", "1", "--var", "name=Ada", "--json")
    assert cli.returncode == 0, cli.stderr
    wheel = sc_compose.compose_multi_pass(request(tmp_path, "single.j2"), passes=({"name": "Ada"},))
    envelope = json.loads(cli.stdout)
    assert wheel.rendered_text == envelope["payload"]["body"] == "hello Ada"
    assert [d.code for d in wheel.warnings] == [d["code"] for d in envelope["diagnostics"]] == ["WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK"]


def test_ordered_mappings_bind_to_root_passes(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "stacked.j2").write_text("---\npass: 2\nrequired_variables: [value]\n---\n---\npass: 1\nrequired_variables: [value]\n---\n{{{ value }}}/{{ value }}", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "render", "--all", "--mode", "file", "--root", str(tmp_path), "--file", "stacked.j2", "--pass", "2", "--var", "value=first", "--pass", "1", "--var", "value=second", "--json")
    assert cli.returncode == 0, cli.stderr
    wheel = sc_compose.compose_multi_pass(request(tmp_path, "stacked.j2"), passes=({"value": "first"}, {"value": "second"}))
    assert wheel.rendered_text == json.loads(cli.stdout)["payload"]["body"] == "first/second"
    assert not wheel.warnings


def test_empty_default_has_tuple_signature_and_fallback(tmp_path: Path) -> None:
    (tmp_path / "single.j2").write_text("hello", encoding="utf-8")
    signature = inspect.signature(sc_compose.compose_multi_pass)
    assert signature.parameters["passes"].default == ()
    assert signature.parameters["passes"].kind == inspect.Parameter.KEYWORD_ONLY
    result = sc_compose.compose_multi_pass(request(tmp_path, "single.j2"))
    assert result.rendered_text == "hello"
    assert [d.code for d in result.warnings] == ["WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK"]



def test_pass_inputs_use_released_variable_map_contract(tmp_path: Path) -> None:
    (tmp_path / "single.j2").write_text("hello", encoding="utf-8")
    for values in [{"": object()}, MappingProxyType({"name": "Ada"})]:
        with pytest.raises(sc_compose.ScValidationError) as caught:
            sc_compose.compose_multi_pass(request(tmp_path, "single.j2"), passes=(values,))
        assert caught.value.code is None
    with pytest.raises(sc_compose.ScValidationError, match="invalid variable name"):
        sc_compose.compose_multi_pass(request(tmp_path, "single.j2"), passes=({"": object()},))
