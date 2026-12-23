"""Deterministic, isolated execution and classification for fuzz probes."""
from __future__ import annotations

import base64
from dataclasses import dataclass, field
import os
from pathlib import Path
import re
import subprocess
import tempfile
from typing import Callable, Optional, Union


@dataclass(frozen=True)
class Result:
    exit: Optional[int]
    stdout: bytes
    stderr: bytes
    directory: Path


@dataclass
class Case:
    id: str
    files: dict[str, Union[str, bytes]]
    args: list[str]
    python: Optional[str] = None
    baseline: bool = True
    oracle: Callable[[Result], Optional[str]] = field(default=lambda _result: None)
    skip_reason: Optional[str] = None


@dataclass(frozen=True)
class Target:
    executable: Path
    directory: Path
    python: bool = False


def execute(case: Case, target: Target, timeout: float) -> Result:
    """Run one case with its own files and HOME beneath the output directory."""
    target.directory.mkdir(parents=True, exist_ok=True)
    directory = Path(tempfile.mkdtemp(prefix="case-", dir=target.directory)).resolve()
    for name, value in case.files.items():
        relative = Path(name)
        if relative.is_absolute() or not relative.parts or ".." in relative.parts:
            raise ValueError(f"unsafe case path: {name!r}")
        path = directory / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(value.encode("utf-8") if isinstance(value, str) else value)
    home = directory / ".home"
    home.mkdir(exist_ok=True)
    env = os.environ.copy()
    env.update(HOME=str(home), USERPROFILE=str(home), TMPDIR=str(directory), TEMP=str(directory), TMP=str(directory))
    args = [str(target.executable)]
    if target.python:
        if case.python is None:
            raise ValueError("Python target requires Python case source")
        args += ["-I", "-c", case.python]
    args += [arg.replace("@DIR", str(directory)) for arg in case.args]
    try:
        completed = subprocess.run(args, cwd=directory, env=env, capture_output=True, timeout=timeout, check=False)
        return Result(completed.returncode, completed.stdout, completed.stderr, directory)
    except subprocess.TimeoutExpired as error:
        return Result(None, error.stdout or b"", error.stderr or b"", directory)


_TIMESTAMP = re.compile(rb"\b\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})\b")
_ELAPSED_MS = re.compile(rb'("elapsed_ms"\s*:\s*)-?\d+(?:\.\d+)?')


def normalize(data: bytes, directory: Path) -> bytes:
    """Remove run-specific paths, timestamps, and elapsed-time receipt fields."""
    for path in {str(directory), str(directory.resolve())}:
        data = data.replace(os.fsencode(path), b"<DIR>")
    data = _TIMESTAMP.sub(b"<TIMESTAMP>", data)
    return _ELAPSED_MS.sub(rb'\g<1>"<ELAPSED_MS>"', data)


def _signature(result: Result) -> tuple:
    return result.exit, normalize(result.stdout, result.directory), normalize(result.stderr, result.directory)


def _bad(result: Result) -> bool:
    return result.exit is None or result.exit < 0 or result.exit == 101 or b"panicked at" in result.stderr


def _usage(result: Result) -> bool:
    combined = result.stdout + result.stderr
    return result.exit == 3 and (b"Usage:" in combined or b"unexpected argument" in combined)


def _safe_text(data: bytes, directory: Path) -> str:
    return normalize(data, directory).decode("utf-8", errors="backslashreplace")


def run_probe(name: str, cases: list[Case], seed: int, head: Target, base: Target,
              head_python: Optional[Target] = None, timeout: float = 20,
              runner: Callable[[Case, Target, float], Result] = execute) -> dict:
    """Run one probe; compare only successful, supported baseline executions."""
    seen: set[str] = set()
    summary = {"confirmed_bugs": 0, "intentional_boundaries": 0, "inconclusive": 0, "void": 0, "skipped": 0, "candidates": 0}
    findings = []
    cases_run = 0
    for case in cases:
        if not case.id or case.id in seen:
            raise ValueError(f"duplicate or empty case id: {case.id!r}")
        seen.add(case.id)
        if case.skip_reason is not None:
            summary["skipped"] += 1
            continue
        if case.python is not None and head_python is None:
            summary["skipped"] += 1
            continue
        target = head_python if case.python is not None else head
        assert target is not None
        first = runner(case, target, timeout)
        cases_run += 1
        reason = "timeout, signal, or panic" if _bad(first) else case.oracle(first)
        first_oracle_reason = reason
        baseline = None
        if reason is None and case.baseline and case.python is None:
            baseline = runner(case, base, timeout)
            if _usage(baseline):
                summary["void"] += 1
                continue
            if baseline.exit == 0 and (first.exit != 0 or normalize(first.stdout, first.directory) != normalize(baseline.stdout, baseline.directory)):
                reason = "head exit or stdout differs from successful baseline"
        if reason is None:
            continue
        results = [first, runner(case, target, timeout), runner(case, target, timeout)]
        repeat_reasons = ["timeout, signal, or panic" if _bad(item) else case.oracle(item) for item in results[1:]]
        reproducible = all(_signature(item) == _signature(first) and repeat_reason == first_oracle_reason
                           for item, repeat_reason in zip(results[1:], repeat_reasons))
        status = "candidate" if reproducible else "inconclusive"
        summary["candidates" if reproducible else "inconclusive"] += 1
        inputs = {key: (value if isinstance(value, str) else {"base64": base64.b64encode(value).decode("ascii")}) for key, value in case.files.items()}
        findings.append({"id": case.id, "status": status, "subsystem": name, "seed": seed,
                         "command": [str(target.executable)] + (["-I", "-c", case.python] if case.python is not None else []) + case.args,
                         "input": inputs, "expected": reason,
                         "observed": {"exit": first.exit, "stdout": _safe_text(first.stdout, first.directory), "stderr": _safe_text(first.stderr, first.directory)},
                         "reproduction_count": 1 + sum(_signature(item) == _signature(first) and repeat_reason == first_oracle_reason
                                                       for item, repeat_reason in zip(results[1:], repeat_reasons))})
    return {"success": True, "data": {"correlation_id": f"{name}-probe", "cases_run": cases_run,
                                      "findings": findings, "summary": summary}, "error": None}
