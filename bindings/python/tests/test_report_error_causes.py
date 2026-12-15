from pathlib import Path

import pytest
import sc_compose


@pytest.mark.parametrize("pattern", ["[", "source.toml"])
def test_report_render_many_cause_appears_once(tmp_path: Path, pattern: str) -> None:
    (tmp_path / "template.html.j2").write_text("{{ body }}", encoding="utf-8")
    (tmp_path / "source.toml").write_text("[spec", encoding="utf-8")
    with pytest.raises(sc_compose.ScConfigError) as caught:
        sc_compose.report_render_many(tmp_path, id="cause", glob=pattern,
                                      template="template.html.j2", output_dir="out")
    assert caught.value.code == "ERR_CONFIG_PARSE"
    chain = []
    error = caught.value
    while error is not None:
        chain.append(str(error))
        error = error.__cause__
    assert len(chain) > 1
    for cause in chain[1:]:
        assert "\n".join(chain).count(cause) == 1, chain
