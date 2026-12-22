"""Raw YAML input uses the same checked decoding boundary as variable files."""
import json
import os
from pathlib import Path
import pytest
import sc_compose
from _errors import expect_error


@pytest.mark.parametrize("contents", [
    "base: &base\n  name: Ada\nchild:\n  <<: *base\n",
    '{"number":18446744073709551616}',
])
def test_yaml_input_has_var_file_validation(tmp_path: Path, contents: str) -> None:
    source = tmp_path / "variables.yaml"
    source.write_text(contents, encoding="utf-8")
    file_error = expect_error(sc_compose.load_var_file(source), "ERR_CONFIG_VARFILE")
    input_error = expect_error(sc_compose.input_value_from_yaml(contents), "ERR_CONFIG_VARFILE")
    assert type(file_error) is type(input_error) is sc_compose.ScError
    assert input_error.code == file_error.code == "ERR_CONFIG_VARFILE"
    for error in (file_error, input_error):
        document = json.loads(error.to_json())
        assert document["code"] == error.code
        assert document["class"] == error.class_name == "CONFIG"
        assert document["details"] == error.details
        assert document["cause"] == error.cause


def test_yaml_input_preserves_scalar_and_sequence_values() -> None:
    assert sc_compose.input_value_from_yaml("42") == 42
    assert sc_compose.input_value_from_yaml("[null, true, '012']") == [None, True, "012"]


def test_non_unicode_path_reaches_native_filesystem_error(tmp_path: Path) -> None:
    source = tmp_path / "missing-\udcff.json"
    error = expect_error(sc_compose.load_var_file(source), "ERR_IO")
    assert type(error) is sc_compose.ScError
    assert error.code == "ERR_IO"
    assert error.class_name == "IO"
    assert error.cause
    assert error.cause[0]["kind"] == "NotFound"
    assert json.loads(error.to_json())["cause"] == error.cause


@pytest.mark.skipif(os.name == "nt", reason="undecodable filesystem bytes are Unix-only")
def test_to_forward_slash_refuses_undecodable_path() -> None:
    error = expect_error(sc_compose.to_forward_slash(os.fsdecode(bytes([120, 255]))), "ERR_ARGUMENT")
    assert error.code == "ERR_ARGUMENT"
    assert error.details["argument"] == {
        "name": "path",
        "expected": "a path that is valid Unicode",
        "given": "a path with undecodable bytes",
    }


def test_render_all_documents_its_own_contract() -> None:
    assert "Render a parsed multi-pass template" in sc_compose.render_all.__doc__
    assert "Render a parsed multi-pass template" not in (sc_compose.compose.__doc__ or "")


@pytest.mark.parametrize("field", ["vars_input", "vars_env", "vars_defaults"])
def test_variable_map_validation_preserves_exception_detail(tmp_path: Path, field: str) -> None:
    error = expect_error(
        sc_compose.ComposeRequest.create(
            tmp_path, sc_compose.ComposeMode.file("t.md.j2"), **{field: {"": 1}}
        ),
        "ERR_ARGUMENT",
    )
    assert error.code == "ERR_ARGUMENT"
    assert error.message == "argument `variable name` must be a non-empty name containing only ASCII letters, digits, '.', '_' or '-'; got "
    assert error.cause == []


def test_composition_fingerprint_getters_agree_and_track_source_changes(tmp_path: Path) -> None:
    template = tmp_path / "fingerprint.md.j2"
    template.write_text("first", encoding="utf-8")
    request = sc_compose.ComposeRequest.create(tmp_path, sc_compose.ComposeMode.file(template.name))
    first = sc_compose.compose(request).composition_sha256
    expanded = sc_compose.expand_includes(template, tmp_path).composition_sha256
    assert first == expanded
    assert first is not None and len(first) == 64
    assert all(char in "0123456789abcdef" for char in first)
    template.write_text("second", encoding="utf-8")
    changed = sc_compose.compose(request).composition_sha256
    assert changed != first
    assert changed == sc_compose.expand_includes(template, tmp_path).composition_sha256
