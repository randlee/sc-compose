"""Raw YAML input uses the same checked decoding boundary as variable files."""
from pathlib import Path
import pytest
import sc_compose


@pytest.mark.parametrize("contents", [
    "base: &base\n  name: Ada\nchild:\n  <<: *base\n",
    '{"number":18446744073709551616}',
])
def test_yaml_input_has_var_file_validation(tmp_path: Path, contents: str) -> None:
    source = tmp_path / "variables.yaml"
    source.write_text(contents, encoding="utf-8")
    with pytest.raises(sc_compose.ScConfigError) as file_error:
        sc_compose.load_var_file(source)
    with pytest.raises(sc_compose.ScConfigError) as input_error:
        sc_compose.input_value_from_yaml(contents)
    assert input_error.value.code == file_error.value.code == "ERR_CONFIG_VARFILE"


def test_yaml_input_preserves_scalar_and_sequence_values() -> None:
    assert sc_compose.input_value_from_yaml("42") == 42
    assert sc_compose.input_value_from_yaml("[null, true, '012']") == [None, True, "012"]


def test_non_unicode_path_reaches_native_filesystem_error(tmp_path: Path) -> None:
    source = tmp_path / "missing-\udcff.json"
    with pytest.raises(sc_compose.ScComposeError) as caught:
        sc_compose.load_var_file(source)
    assert caught.value.code == "ERR_IO"
    assert caught.value.__cause__ is not None


def test_render_all_documents_its_own_contract() -> None:
    assert "Render a parsed multi-pass template" in sc_compose.render_all.__doc__
    assert "Render a parsed multi-pass template" not in (sc_compose.compose.__doc__ or "")


@pytest.mark.parametrize("field", ["vars_input", "vars_env", "vars_defaults"])
def test_variable_map_validation_preserves_exception_detail(tmp_path: Path, field: str) -> None:
    with pytest.raises(sc_compose.ScComposeError) as caught:
        sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file("t.md.j2"), **{field: {"": 1}})
    assert caught.value.code == "ERR_ARGUMENT"
    assert caught.value.message == "argument `variable name` must be a non-empty name containing only ASCII letters, digits, '.', '_' or '-'; got "
    assert caught.value.__cause__ is None


def test_composition_fingerprint_getters_agree_and_track_source_changes(tmp_path: Path) -> None:
    template = tmp_path / "fingerprint.md.j2"
    template.write_text("first", encoding="utf-8")
    request = sc_compose.ComposeRequest(tmp_path, sc_compose.ComposeMode.file(template.name))
    first = sc_compose.compose(request).composition_sha256
    expanded = sc_compose.expand_includes(template, tmp_path).composition_sha256
    assert first == expanded
    assert first is not None and len(first) == 64
    assert all(char in "0123456789abcdef" for char in first)
    template.write_text("second", encoding="utf-8")
    changed = sc_compose.compose(request).composition_sha256
    assert changed != first
    assert changed == sc_compose.expand_includes(template, tmp_path).composition_sha256
