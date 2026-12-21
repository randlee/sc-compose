from pathlib import Path

import pytest
import sc_compose


@pytest.mark.parametrize(
    ("pattern", "exception", "code"),
    [
        ("[", sc_compose.ScComposeError, "ERR_ARGUMENT"),
        ("source.toml", sc_compose.ScConfigError, "ERR_CONFIG_PARSE"),
    ],
)
def test_report_render_many_cause_appears_once(
    tmp_path: Path, pattern: str, exception: type[Exception], code: str
) -> None:
    (tmp_path / "template.html.j2").write_text("{{ body }}", encoding="utf-8")
    (tmp_path / "source.toml").write_text("[spec", encoding="utf-8")
    with pytest.raises(exception) as caught:
        sc_compose.report_render_many(tmp_path, id="cause", glob=pattern,
                                      template="template.html.j2", output_dir="out")
    assert type(caught.value) is exception
    assert caught.value.code == code
    chain = []
    error = caught.value
    while error is not None:
        chain.append(str(error))
        error = error.__cause__
    assert len(chain) > 1
    for cause in chain[1:]:
        assert "\n".join(chain).count(cause) == 1, chain
