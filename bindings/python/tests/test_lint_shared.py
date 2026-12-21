"""Regression coverage for the shared repository lint operation."""
from __future__ import annotations

import json
from pathlib import Path

import sc_compose
from _errors import expect_error

from _cli import cli_run


def _report(report: sc_compose.LintReport) -> dict:
    return {"schema_version": report.schema_version, "payload": report.payload,
            "diagnostics": report.diagnostics}


def test_wheel_sweep_writes_both_reported_artifacts(tmp_path: Path, sc_compose_cli: Path) -> None:
    root = tmp_path.resolve()
    (root / "clean.json.j2").write_text('{"value": {{ value | tojson }}}\n', encoding="utf-8")
    wheel = sc_compose.lint_templates(root=root)
    payload = wheel.payload
    raw = root / payload["raw_artifact"]
    html = root / payload["report"]
    assert raw.is_file()
    assert html.is_file()
    assert raw.read_text(encoding="utf-8") == payload["stdout"]
    assert json.loads(raw.read_text(encoding="utf-8")) == payload["raw_payload"]
    cli = cli_run(sc_compose_cli, "lint", "--root", str(root), "--json")
    assert cli.returncode == payload["exit_status"] == 0, cli.stderr
    assert _report(wheel) == json.loads(cli.stdout)


def test_sweep_configuration_error_returns_the_cli_report(tmp_path: Path, sc_compose_cli: Path) -> None:
    root = tmp_path.resolve()
    (root / "broken.json.j2").write_text('@<absent.json.j2>\n', encoding="utf-8")
    wheel = sc_compose.lint_templates(root=root)
    cli = cli_run(sc_compose_cli, "lint", "--root", str(root), "--json")
    assert cli.returncode == 3, cli.stderr
    assert _report(wheel) == json.loads(cli.stdout)
    assert wheel.payload["outcome"] == "config_error"
    assert wheel.payload["exit_status"] == 3
    assert (root / wheel.payload["raw_artifact"]).is_file()
    assert (root / wheel.payload["report"]).is_file()


def test_missing_lint_root_keeps_the_library_io_error(tmp_path: Path) -> None:
    missing = tmp_path / "missing-root"
    caught = expect_error(sc_compose.lint_templates(root=missing), "ERR_IO")
    assert type(caught) is sc_compose.ScError

    assert caught.code == sc_compose.DiagnosticCode.ERR_IO
    assert caught.message == f"I/O failed: failed to access {missing}"
    assert caught.cause[0]["kind"] == "NotFound"
    assert isinstance(caught.cause[0]["os_error"], int)
    document = json.loads(caught.to_json())
    assert document["cause"] == caught.cause
    assert document["details"] == caught.details
    assert caught.hints == [
        "Check that the path in details exists, is the right kind of file and is readable or writable by this user, then retry."
    ]


def test_artifact_write_failure_keeps_the_cli_error_code(tmp_path: Path, sc_compose_cli: Path) -> None:
    root = tmp_path.resolve()
    (root / "clean.json.j2").write_text('{"value": {{ value | tojson }}}\n', encoding="utf-8")
    (root / "reports").write_text("a file blocks the artifact directory", encoding="utf-8")
    cli = cli_run(sc_compose_cli, "lint", "--root", str(root), "--json")
    assert cli.returncode == 3, cli.stderr
    assert json.loads(cli.stdout)["diagnostics"][0]["code"] == "ERR_IO"
    caught = expect_error(sc_compose.lint_templates(root=root), "ERR_IO")
    assert type(caught) is sc_compose.ScError
    assert caught.code == "ERR_IO"
