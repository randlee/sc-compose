"""PT-008: the additive wheel entry applies the CLI all-pass contract."""
from __future__ import annotations

import inspect
import json
from pathlib import Path
from types import MappingProxyType

import pytest
import sc_compose
from _errors import expect_error

from _cli import cli_run


def request(root: Path, name: str) -> sc_compose.ComposeRequest:
    return sc_compose.ComposeRequest.create(root=root, mode=sc_compose.ComposeMode.file(name))


def test_exact_count_refusal_matches_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "stacked.j2").write_text("---\npass: 2\n---\n---\npass: 1\n---\nhello", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "render", "--all", "--mode", "file", "--root", str(tmp_path), "--file", "stacked.j2", "--pass", "2", "--var", "name=Ada", "--json")
    assert cli.returncode == 3, cli.stdout + cli.stderr
    error = expect_error(sc_compose.compose_multi_pass(request(tmp_path, "stacked.j2"), passes=({"name": "Ada"},)), "ERR_ARGUMENT")
    assert type(error) is sc_compose.ScError
    assert error.class_name == "ARGUMENT"
    assert error.code == json.loads(cli.stdout)["diagnostics"][0]["code"] == "ERR_ARGUMENT"
    assert json.loads(error.to_json())["details"] == error.details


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
    for values, code in [({"": object()}, "ERR_ARGUMENT"), (MappingProxyType({"name": "Ada"}), "ERR_ARGUMENT")]:
        error = expect_error(sc_compose.compose_multi_pass(request(tmp_path, "single.j2"), passes=(values,)), code)
        assert type(error) is sc_compose.ScError
        assert error.class_name == "ARGUMENT"
        assert error.code == code
        assert json.loads(error.to_json())["details"] == error.details
    error = expect_error(sc_compose.compose_multi_pass(request(tmp_path, "single.j2"), passes=({"": object()},)), "ERR_ARGUMENT")
    assert type(error) is sc_compose.ScError
    assert error.class_name == "ARGUMENT"
    assert error.message == "argument `variable name` must be a non-empty name containing only ASCII letters, digits, '.', '_' or '-'; got "
    assert error.cause == []
    assert json.loads(error.to_json())["cause"] == []


def test_validate_all_and_checked_render_match_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "stacked.j2").write_text("---\npass: 2\nrequired_variables: [value]\n---\n---\npass: 1\nrequired_variables: [value]\n---\n{{{ value }}}/{{ value }}", encoding="utf-8")
    args = ("validate", "--all", "--mode", "file", "--root", str(tmp_path), "--file", "stacked.j2", "--pass", "2", "--var", "value=first", "--pass", "1", "--var", "value=second", "--json")
    cli = cli_run(sc_compose_cli, *args)
    assert cli.returncode == 0, cli.stderr + cli.stdout
    wheel = sc_compose.validate(request(tmp_path, "stacked.j2"), passes=({"value": "first"}, {"value": "second"}))
    envelope = json.loads(cli.stdout)
    assert wheel.ok == envelope["payload"]["valid"] is True
    assert [d.code for d in wheel.errors] == [d["code"] for d in envelope["diagnostics"] if d["severity"] == "error"]
    checked = sc_compose.validate(request(tmp_path, "stacked.j2"), passes=({"value": "first"}, {"value": "second"}), check_render=True)
    checked_cli = cli_run(sc_compose_cli, *args, "--check-render")
    assert checked.ok == json.loads(checked_cli.stdout)["payload"]["valid"] is True


def test_verify_all_matches_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "stacked.j2").write_text("---\npass: 2\nrequired_variables: [value]\n---\n---\npass: 1\nrequired_variables: [value]\n---\n{{{ value }}}/{{ value }}", encoding="utf-8")
    deployed = tmp_path / "deployed.txt"
    deployed.write_text("first/second", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "verify", "--all", "--mode", "file", "--root", str(tmp_path), "--against", "stacked.j2", "--pass", "2", "--var", "value=first", "--pass", "1", "--var", "value=second", "--json", str(deployed))
    assert cli.returncode == 0, cli.stderr + cli.stdout
    wheel = sc_compose.verify(request(tmp_path, "stacked.j2"), deployed, passes=({"value": "first"}, {"value": "second"}))
    assert wheel.clean == json.loads(cli.stdout)["payload"]["clean"] is True


def test_verify_builtin_override_and_unknown_name(tmp_path: Path, sc_compose_cli: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("SC_RENDER_DATE", "2001-02-03")
    (tmp_path / "date.j2").write_text("{{ RENDER_DATE }}", encoding="utf-8")
    deployed = tmp_path / "deployed.txt"
    deployed.write_text("2000-01-01", encoding="utf-8")
    req = request(tmp_path, "date.j2")
    assert not sc_compose.verify(req, deployed).clean
    assert sc_compose.verify(req, deployed, builtin_vars=[("RENDER_DATE", "2000-01-01")]).clean
    cli = cli_run(sc_compose_cli, "verify", "--mode", "file", "--root", str(tmp_path), "--against", "date.j2", "--builtin-var", "INVALID_BUILTIN=x", "--json", str(deployed))
    error = expect_error(sc_compose.verify(req, deployed, builtin_vars=[("INVALID_BUILTIN", "x")]), "ERR_ARGUMENT")
    assert type(error) is sc_compose.ScError
    assert error.class_name == "ARGUMENT"
    assert error.code == json.loads(cli.stdout)["diagnostics"][0]["code"]
    assert json.loads(error.to_json())["details"] == error.details


def test_validate_all_reports_missing_values_like_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "single.j2").write_text("---\nrequired_variables: [name]\n---\nhello {{ name }}", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "validate", "--all", "--mode", "file", "--root", str(tmp_path), "--file", "single.j2", "--json")
    envelope = json.loads(cli.stdout)
    wheel = sc_compose.validate(request(tmp_path, "single.j2"), passes=())
    assert wheel.ok == envelope["payload"]["valid"] is False
    assert [d.code for d in wheel.errors] == [d["code"] for d in envelope["diagnostics"] if d["severity"] == "error"]


def test_validate_and_verify_new_parameters_are_keyword_only() -> None:
    validate_signature = inspect.signature(sc_compose.validate)
    verify_signature = inspect.signature(sc_compose.verify)
    assert validate_signature.parameters["passes"].default is None
    assert verify_signature.parameters["passes"].default is None
    assert verify_signature.parameters["builtin_vars"].default == ()
    for signature, name in [(validate_signature, "passes"), (verify_signature, "passes"), (verify_signature, "builtin_vars")]:
        assert signature.parameters[name].kind == inspect.Parameter.KEYWORD_ONLY
