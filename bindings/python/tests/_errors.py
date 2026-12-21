"""Assertions for the canonical error values returned by migrated wheel APIs."""
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

import sc_compose


class StartsWith(str):
    """Match only the stable prefix of a Python-originated cause's text."""

    def __eq__(self, other: object) -> bool:
        return isinstance(other, str) and other.startswith(str(self))


def canonical(path: Path) -> str:
    """Spell a local path as Rust's `fs::canonicalize` does: verbatim on Windows."""
    resolved = str(path.resolve())
    return "\\\\?\\" + resolved if sys.platform == "win32" else resolved


def expect_error(result: object, code: str) -> sc_compose.ScError:
    """Require the returned error contract and its exact wire code."""
    assert isinstance(result, sc_compose.ScError), repr(result)
    assert result.code == code
    return result


def assert_document(result: sc_compose.ScError, expected: dict[str, Any]) -> None:
    """Compare the whole canonical document, including every cause and detail."""
    actual = json.loads(result.to_json())
    assert actual == expected
    assert actual["code"] == result.code
    assert actual["class"] == result.class_name
    assert actual["severity"] == result.severity
    assert actual["message"] == result.message
    assert actual["details"] == result.details
    assert actual["hints"] == result.hints
    assert actual["cause"] == result.cause
