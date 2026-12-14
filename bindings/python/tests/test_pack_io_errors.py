import pytest

import sc_compose


def test_unreadable_example_reports_read_error(tmp_path):
    (tmp_path / "examples").write_text("not a directory")
    with pytest.raises(sc_compose.ScConfigError) as caught:
        sc_compose.list_examples(data_dir=tmp_path)
    assert caught.value.code == "ERR_CONFIG_READ"
