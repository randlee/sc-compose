from __future__ import annotations

import json
from pathlib import Path
import subprocess

import pytest

from _cli import (
    CLI_BUILD_HANG_GUARD_SECONDS,
    resolve_sc_compose_cli,
    run_with_failure_output,
)


def test_resolve_cli_uses_supplied_binary_without_cargo(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    executable = tmp_path / "sc-compose"
    executable.touch()
    monkeypatch.setenv("SC_COMPOSE_TEST_CLI", str(executable))

    def unexpected_build(*_args, **_options):
        pytest.fail("a supplied prebuilt CLI must bypass Cargo")

    monkeypatch.setattr(subprocess, "run", unexpected_build)

    assert resolve_sc_compose_cli() == executable.resolve()


def test_resolve_cli_builds_once_and_serializes_windows_path(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("SC_COMPOSE_TEST_CLI", raising=False)
    executable = Path(r"C:\Users\runner\temp\sc-compose.exe")
    calls = []

    def completed(command, **options):
        calls.append(command)
        assert options["timeout"] == CLI_BUILD_HANG_GUARD_SECONDS
        return subprocess.CompletedProcess(
            command,
            0,
            json.dumps(
                {
                    "reason": "compiler-artifact",
                    "target": {"name": "sc-compose"},
                    "executable": str(executable),
                }
            )
            + "\n",
            "",
        )

    monkeypatch.setattr(subprocess, "run", completed)

    assert resolve_sc_compose_cli() == executable
    assert len(calls) == 1
    assert calls[0][:2] == ["cargo", "build"]


def test_cli_build_timeout_reports_output_and_does_not_retry(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("SC_COMPOSE_TEST_CLI", raising=False)
    calls = []

    def stalled(command, **options):
        calls.append(command)
        assert options["timeout"] == CLI_BUILD_HANG_GUARD_SECONDS
        raise subprocess.TimeoutExpired(
            command,
            options["timeout"],
            output="cargo stdout",
            stderr="cargo stderr",
        )

    monkeypatch.setattr(subprocess, "run", stalled)
    with pytest.raises(pytest.fail.Exception) as failure:
        resolve_sc_compose_cli()

    assert "cargo stdout" in str(failure.value)
    assert "cargo stderr" in str(failure.value)
    assert len(calls) == 1


def test_shared_child_guard_preserves_completed_output_without_retry(monkeypatch):
    completed = subprocess.CompletedProcess(["child"], 3, "child stdout", "child stderr")
    calls = []

    def finish(command, **options):
        calls.append((command, options))
        return completed

    monkeypatch.setattr(subprocess, "run", finish)
    assert run_with_failure_output(["child"], purpose="controlled child", timeout=17) is completed
    assert len(calls) == 1
    assert calls[0][1]["timeout"] == 17


def test_shared_child_guard_reports_timeout_output_without_retry(monkeypatch):
    calls = []

    def expired(command, **options):
        calls.append((command, options))
        raise subprocess.TimeoutExpired(
            command, options["timeout"], output="captured stdout", stderr="captured stderr"
        )

    monkeypatch.setattr(subprocess, "run", expired)
    with pytest.raises(pytest.fail.Exception) as caught:
        run_with_failure_output(["child"], purpose="controlled child", timeout=17)
    message = str(caught.value)
    assert "controlled child" in message
    assert "captured stdout" in message and "captured stderr" in message
    assert len(calls) == 1
    assert calls[0][1]["timeout"] == 17
