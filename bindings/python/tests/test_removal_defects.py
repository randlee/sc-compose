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
    with pytest.raises(sc_compose.ScConfigError) as caught:
        sc_compose.load_var_file(source)
    assert caught.value.code == "ERR_CONFIG_READ"
    assert caught.value.__cause__ is not None
