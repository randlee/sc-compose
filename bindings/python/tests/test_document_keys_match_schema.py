"""Real failures retain the schema's fields and the canonical wire order."""
import json
import re
from pathlib import Path

import pytest
import sc_compose as sc

from _errors import expect_error

SCHEMA = json.loads((Path(__file__).resolve().parents[3] / "crates/sc-error/schema/error-1.json").read_text())
CATALOG_SCHEMA = json.loads((Path(__file__).resolve().parents[3] / "schemas/catalog-1.json").read_text())
KEY_ORDER = ["schema", "code", "class", "severity", "message", "details", "hints", "cause"]


@pytest.fixture
def failures(tmp_path):
    return [
        expect_error(sc.render_template(object(), {}), "ERR_ARGUMENT"),
        expect_error(sc.input_value_from_yaml("value: .nan\n"), "ERR_VAL_OBJECT_SHAPE"),
        expect_error(sc.load_var_file(tmp_path / "missing.yaml"), "ERR_IO"),
        expect_error(sc.extract_variables('{"name": "{{ name }}"}', '{', format="json"), "ERR_EXTRACT_JSON_MALFORMED"),
    ]


def test_required_keys_present(failures):
    assert len(failures) == 4
    assert [error.class_name for error in failures] == ["ARGUMENT", "VALIDATION", "IO", "EXTRACT"]
    for error in failures:
        document = json.loads(error.to_json())
        assert set(SCHEMA["required"]) <= document.keys()
        assert document["schema"] == SCHEMA["properties"]["schema"]["const"]


def test_key_order_is_fixed(failures):
    for error in failures:
        assert list(json.loads(error.to_json())) == KEY_ORDER


def test_hints_never_empty(failures):
    for error in failures:
        hints = json.loads(error.to_json())["hints"]
        assert hints == error.hints
        assert len(hints) >= SCHEMA["properties"]["hints"]["minItems"]
        assert all(isinstance(hint, str) and hint for hint in hints)


def test_both_schemas_accept_the_same_code_text():
    pattern = SCHEMA["properties"]["code"]["pattern"]
    assert CATALOG_SCHEMA["$defs"]["error"]["properties"]["code"]["pattern"] == pattern
    for text in ("ERR_IO", "A", "A1_", "DEVICE.LOST", "A.B.C2"):
        assert re.search(pattern, text), text
    for text in ("", "a", "1A", "_A", "A.", ".A", "A..B", "A.1", "A._", "A-B", "DEVICE.lost"):
        assert not re.search(pattern, text), text


def test_failures_match_the_code_pattern(failures):
    for error in failures:
        assert re.search(SCHEMA["properties"]["code"]["pattern"], error.code), error.code
