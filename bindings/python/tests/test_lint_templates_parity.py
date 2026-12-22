from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

import pytest
import sc_compose
from _errors import expect_error
from _cli import cli_run


def _cli_lint(executable: Path, root: Path, *templates: str) -> dict[str, Any]:
    output = cli_run(executable, "lint", *templates, "--root", str(root), "--json")
    assert output.returncode in (0, 2), output.stderr
    return json.loads(output.stdout)


def _wheel_report(report: sc_compose.LintReport) -> dict[str, Any]:
    return {
        "schema_version": report.schema_version,
        "payload": report.payload,
        "diagnostics": report.diagnostics,
    }


def test_lint_templates_parity(tmp_path: Path, sc_compose_cli: Path) -> None:
    root = tmp_path.resolve()
    clean = root / "templates" / "clean.json.j2"
    invalid = root / "nested" / "invalid.json.j2"
    clean.parent.mkdir(parents=True)
    invalid.parent.mkdir(parents=True)
    clean.write_text('{"value": {{ value | tojson }}}\n', encoding="utf-8")
    invalid.write_text('{"value": "{{ value }}"}\n', encoding="utf-8")

    named_wheel = sc_compose.lint_templates([Path("nested/invalid.json.j2")], root=root)
    named_cli = _cli_lint(sc_compose_cli, root, "nested/invalid.json.j2")
    assert _wheel_report(named_wheel) == named_cli

    sweep_wheel = sc_compose.lint_templates(root=root)
    sweep_cli = _cli_lint(sc_compose_cli, root)
    assert _wheel_report(sweep_wheel) == sweep_cli


def test_lint_templates_parity_canonicalizes_parent_components(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    root = tmp_path.resolve()
    invalid = root / "nested" / "invalid.json.j2"
    invalid.parent.mkdir(parents=True)
    invalid.write_text('{"value": "{{ value }}"}\n', encoding="utf-8")
    template = Path("nested/../nested/invalid.json.j2")

    wheel = sc_compose.lint_templates([template], root=root)
    cli = _cli_lint(sc_compose_cli, root, str(template))

    assert _wheel_report(wheel) == cli


def test_lint_templates_parity_resolves_symlinked_template(
    tmp_path: Path, sc_compose_cli: Path
) -> None:
    root = tmp_path.resolve()
    target = root / "nested" / "invalid.json.j2"
    target.parent.mkdir(parents=True)
    target.write_text('{"value": "{{ value }}"}\n', encoding="utf-8")
    link = root / "linked.json.j2"
    try:
        link.symlink_to(target)
    except OSError as error:
        if os.name == "nt":
            import pytest

            pytest.skip(f"Windows cannot create a symlink without privileges: {error}")
        raise

    wheel = sc_compose.lint_templates([link], root=root)
    cli = _cli_lint(sc_compose_cli, root, str(link))

    assert _wheel_report(wheel) == cli


def test_named_lint_finding_has_mode_and_migration(tmp_path: Path, sc_compose_cli: Path) -> None:
    root = tmp_path.resolve()
    template = root / "invalid.json.j2"
    template.write_text('{"value": "{{ value }}"}\n', encoding="utf-8")
    wheel = sc_compose.lint_templates([template], root=root)
    output = cli_run(sc_compose_cli, "lint", str(template), "--root", str(root), "--json")
    assert output.returncode == 2, output.stderr
    cli = json.loads(output.stdout)
    assert _wheel_report(wheel) == cli
    finding = cli["payload"]["findings"][0]
    assert finding["mode"] == "auto"
    assert finding["diagnostic_code"] == "ERR_JSON_MODE_CONTRACT"
    assert "migration" in finding["migration_recommendation"]
    sweep = sc_compose.lint_templates(root=root)
    assert sweep.payload["findings"][0] == finding


def test_native_lint_signature_and_generator_inputs_stay_compatible(tmp_path: Path) -> None:
    import inspect

    signature = inspect.signature(sc_compose.lint_templates)
    assert signature.parameters["templates"].default == ()
    assert signature.parameters["root"].default == "."
    assert signature.parameters["root"].kind == inspect.Parameter.KEYWORD_ONLY
    template = tmp_path / "plain.md.j2"
    template.write_text("plain text\n", encoding="utf-8")
    listed = sc_compose.lint_templates([template], root=tmp_path)
    generated = sc_compose.lint_templates((path for path in [template]), root=tmp_path)
    assert _wheel_report(generated) == _wheel_report(listed)
    invalid = expect_error(sc_compose.lint_templates(42, root=tmp_path), "ERR_ARGUMENT")
    assert type(invalid) is sc_compose.ScError
    assert invalid.code == "ERR_ARGUMENT"
    assert invalid.message == "argument `templates` must be an iterable of paths; got int"
