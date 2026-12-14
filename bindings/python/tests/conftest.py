from __future__ import annotations

from pathlib import Path

import pytest

from _cli import resolve_sc_compose_cli


@pytest.fixture(scope="session")
def sc_compose_cli() -> Path:
    """Build or reuse the CLI once for all wheel-to-CLI parity tests."""
    return resolve_sc_compose_cli()
