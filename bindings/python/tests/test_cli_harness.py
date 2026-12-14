from __future__ import annotations

from pathlib import Path
import subprocess

import pytest

from _cli import (
    CLI_BUILD_HANG_GUARD_SECONDS,
    resolve_sc_compose_cli,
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


def test_resolve_cli_builds_once_and_returns_the_binary(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("SC_COMPOSE_TEST_CLI", raising=False)
    executable = tmp_path / "sc-compose"
    calls = []

    def completed(command, **options):
        calls.append(command)
        assert options["timeout"] == CLI_BUILD_HANG_GUARD_SECONDS
        return subprocess.CompletedProcess(
            command,
            0,
            '{"reason":"compiler-artifact","target":{"name":"sc-compose"},'
            f'"executable":"{executable}"}}\n',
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
