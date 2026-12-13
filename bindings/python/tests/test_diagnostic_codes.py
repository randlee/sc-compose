"""Check native Python constants against the canonical Rust code spellings."""

import re
from pathlib import Path

import sc_compose


def test_every_rust_diagnostic_code_is_exposed():
    schema = (
        Path(__file__).resolve().parents[3]
        / "crates/sc-composer/src/diagnostics/schema.rs"
    ).read_text(encoding="utf-8")
    expected = set(re.findall(r'(?:Self::)?(?:Err|Warn|Info)\w+\s*=>\s*"([A-Z][A-Z0-9_]+)"', schema))
    assert "ERR_RESOLVE_ESCAPE" in expected
    exposed = {
        name
        for name in vars(sc_compose.DiagnosticCode)
        if name.startswith(("ERR_", "WARN_", "INFO_"))
    }
    assert exposed == expected
    for code in expected:
        assert getattr(sc_compose.DiagnosticCode, code) == code
