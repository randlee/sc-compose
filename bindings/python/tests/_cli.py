from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
from typing import Any

import pytest


REPOSITORY_ROOT = Path(__file__).resolve().parents[3]
CLI_BUILD_HANG_GUARD_SECONDS = 30 * 60
CLI_RUN_HANG_GUARD_SECONDS = 30 * 60


def resolve_sc_compose_cli() -> Path:
    supplied = os.environ.get("SC_COMPOSE_TEST_CLI")
    if supplied:
        executable = Path(supplied).resolve()
        if not executable.is_file():
            pytest.fail(f"SC_COMPOSE_TEST_CLI is not a prebuilt executable: {executable}")
        return executable

    command = [
        "cargo",
        "build",
        "-j",
        "2",
        "-p",
        "sc-compose",
        "--bin",
        "sc-compose",
        "--message-format=json",
    ]
    try:
        built = subprocess.run(
            command,
            cwd=REPOSITORY_ROOT,
            check=True,
            capture_output=True,
            text=True,
            timeout=CLI_BUILD_HANG_GUARD_SECONDS,
        )
    except subprocess.TimeoutExpired as error:
        pytest.fail(
            f"CLI setup cargo build exceeded its {CLI_BUILD_HANG_GUARD_SECONDS}s hang guard; "
            f"stdout={error.stdout!r}; stderr={error.stderr!r}"
        )

    artifacts = [
        json.loads(line)
        for line in built.stdout.splitlines()
        if line.startswith("{")
    ]
    executables = [
        Path(artifact["executable"])
        for artifact in artifacts
        if artifact.get("reason") == "compiler-artifact"
        and artifact.get("executable")
        and artifact.get("target", {}).get("name") == "sc-compose"
    ]
    if len(executables) != 1:
        pytest.fail(f"expected one sc-compose CLI build artifact, got {executables}")
    return executables[0]


def cli_run(
    executable: Path,
    *args: str,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    child_env = os.environ.copy()
    if env is not None:
        child_env = {
            key: value for key, value in child_env.items() if not key.startswith("PT_")
        }
        child_env.update(env)
    command = [str(executable), *args]
    return run_with_failure_output(
        command,
        purpose="prebuilt sc-compose CLI",
        cwd=REPOSITORY_ROOT,
        env=child_env,
        check=False,
        capture_output=True,
        text=True,
    )


def run_with_failure_output(
    command: list[str],
    *,
    purpose: str,
    timeout: float = CLI_RUN_HANG_GUARD_SECONDS,
    **options: Any,
) -> subprocess.CompletedProcess[str]:
    """Bound a child only on failure, preserving its completed result and output."""
    try:
        return subprocess.run(command, timeout=timeout, **options)
    except subprocess.TimeoutExpired as error:
        pytest.fail(
            f"{purpose} exceeded its {timeout}s hang guard; "
            f"stdout={error.stdout!r}; stderr={error.stderr!r}"
        )


def cli_payload(
    executable: Path,
    *args: str,
    env: dict[str, str] | None = None,
) -> dict[str, Any]:
    output = cli_run(executable, *args, env=env)
    if output.returncode != 0:
        raise subprocess.CalledProcessError(
            output.returncode,
            output.args,
            output.stdout,
            output.stderr,
        )
    return json.loads(output.stdout)["payload"]
