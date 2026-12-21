"""Io, Other and nested Error links retain their native source order."""
import errno
import json

import pytest
import sc_compose as sc

from _errors import expect_error

DOCUMENT_KEYS = {"schema", "code", "class", "severity", "message", "details", "hints", "cause"}


@pytest.fixture
def nested_failure(tmp_path):
    # SourceEntry::load -> invalid_metadata -> parse_report_spec -> TOML parser.
    (tmp_path / "template.html.j2").write_text("{{ body }}", encoding="utf-8")
    (tmp_path / "source.toml").write_text("[spec", encoding="utf-8")
    return expect_error(sc.report_render_many(
        tmp_path, id="chain", glob="source.toml", template="template.html.j2", output_dir="out"
    ), "ERR_CONFIG_PARSE")


def test_errno_cause_is_io_link(tmp_path):
    missing = tmp_path / "missing.yaml"
    error = expect_error(sc.load_var_file(missing), "ERR_IO")
    assert len(error.cause) == 1
    link = error.cause[0]
    assert set(link) == {"message", "kind", "os_error"}
    assert isinstance(link["message"], str) and link["message"]
    assert link["kind"] == "NotFound"
    assert type(link["os_error"]) is int
    assert link["os_error"] == errno.ENOENT
    assert json.loads(error.to_json())["cause"] == [link]


def test_other_cause_shape():
    class BrokenPath:
        def __fspath__(self):
            raise RuntimeError("controlled caller path failure")

    error = expect_error(sc.load_var_file(BrokenPath()), "ERR_ARGUMENT")
    assert error.cause == [{"message": "RuntimeError: controlled caller path failure"}]
    assert json.loads(error.to_json())["cause"] == error.cause


def test_error_cause_is_nested_document(nested_failure):
    link = nested_failure.cause[0]
    assert set(link) == DOCUMENT_KEYS
    assert link["schema"] == "sc-error/1"
    assert link["code"] == "ERR_CONFIG_PARSE"
    assert link["class"] == "CONFIG"
    assert link["severity"] == "error"
    assert link["message"] == "failed to load render-many source entry"
    assert link["hints"]
    assert json.loads(nested_failure.to_json())["cause"] == nested_failure.cause


def test_cause_order_nearest_first(nested_failure):
    assert nested_failure.message == "failed to render the source set"
    assert len(nested_failure.cause) == 1
    entry = nested_failure.cause[0]
    assert entry["message"] == "failed to load render-many source entry"
    assert len(entry["cause"]) == 1
    metadata = entry["cause"][0]
    assert metadata["message"] == "invalid metadata in source.toml"
    assert len(metadata["cause"]) == 1
    spec = metadata["cause"][0]
    assert set(spec) == DOCUMENT_KEYS
    assert spec["code"] == "ERR_CONFIG_PARSE"
    assert spec["message"] == "failed to parse semantic spec TOML"
    assert len(spec["cause"]) == 1
    parser = spec["cause"][0]
    assert set(parser) == {"message"}
    assert isinstance(parser["message"], str) and parser["message"]
    messages = [nested_failure.message, entry["message"], metadata["message"], spec["message"], parser["message"]]
    assert len(messages) == len(set(messages)) == 5
