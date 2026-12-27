"""The published JSON schemas accept what the libraries write.

Rust tests in crates/sc-composer/tests (error_catalog.rs, error_documents.rs) keep the samples equal to real output.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "crates/sc-error/tests/fixtures"


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def validator(path: str) -> Draft202012Validator:
    schema = load(ROOT / path)
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema)


CATALOG = validator("schemas/catalog-1.json")
DOCUMENT = validator("crates/sc-error/schema/error-1.json")
BAD_CODES = ["A..B", ".A", "A.", "a.B", "A.1B", "_A"]


def test_the_sample_catalog_is_valid() -> None:
    sample = load(FIXTURES / "catalog.sample.json")
    assert "DEMO.RATE_LOW" in [entry["code"] for entry in sample["errors"]]
    CATALOG.validate(sample)


@pytest.mark.parametrize("name", sorted(load(FIXTURES / "documents.sample.json")))
def test_every_way_to_build_an_error_gives_a_valid_document(name: str) -> None:
    DOCUMENT.validate(load(FIXTURES / "documents.sample.json")[name])


@pytest.mark.parametrize("code", BAD_CODES)
def test_both_schemas_reject_a_malformed_code(code: str) -> None:
    catalog = load(FIXTURES / "catalog.sample.json")
    catalog["errors"][0]["code"] = code
    assert [list(error.path) for error in CATALOG.iter_errors(catalog)] == [["errors", 0, "code"]]
    document = load(FIXTURES / "documents.sample.json")["enum with typed values"]
    document["code"] = code
    assert [list(error.path) for error in DOCUMENT.iter_errors(document)] == [["code"]]


def test_a_cause_that_is_an_error_document_must_be_valid_too() -> None:
    document = load(FIXTURES / "documents.sample.json")["source: an error without a hint"]
    document["cause"][0]["code"] = "bad code"
    assert not DOCUMENT.is_valid(document)
