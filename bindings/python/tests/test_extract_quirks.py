"""Phase-Z extraction diagnostics retain CLI/wheel code parity."""
from __future__ import annotations

import pytest
import sc_compose


@pytest.mark.parametrize(
    "format,template,rendered,code",
    [
        ("yaml", 'value: "{{ value }}"', "value: 7", "ERR_EXTRACT_YAML_SHAPE_MISMATCH"),
        ("raw", "Hello {{ name }}", "Goodbye Ada", "ERR_EXTRACT_RAW_STATIC_MISMATCH"),
        ("json", '{"value":"{{ first }}{{ second }}"}', '{"value":"AB"}', "ERR_EXTRACT_AMBIGUOUS"),
        ("yaml", 'value: "{{ first }}{{ second }}"', "value: AB", "ERR_EXTRACT_AMBIGUOUS"),
        ("toml", 'value = "{{ first }}{{ second }}"', 'value = "AB"', "ERR_EXTRACT_AMBIGUOUS"),
    ],
)
def test_extraction_refusal_code_matches_cli(
    assert_extract_error,
    format: str, template: str, rendered: str, code: str,
) -> None:
    assert_extract_error(template, rendered, format, code)


def test_registered_raw_static_code_is_exposed() -> None:
    assert sc_compose.DiagnosticCode.ERR_EXTRACT_RAW_STATIC_MISMATCH == "ERR_EXTRACT_RAW_STATIC_MISMATCH"
