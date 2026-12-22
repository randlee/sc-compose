from pathlib import Path

import pytest
import sc_compose
from _errors import expect_error


@pytest.mark.parametrize(
    ("pattern", "code"),
    [
        ("[", "ERR_ARGUMENT"),
        ("source.toml", "ERR_CONFIG_PARSE"),
    ],
    ids=["[-ScComposeError-ERR_ARGUMENT", "source.toml-ScConfigError-ERR_CONFIG_PARSE"],
)
def test_report_render_many_cause_appears_once(
    tmp_path: Path, pattern: str, code: str
) -> None:
    (tmp_path / "template.html.j2").write_text("{{ body }}", encoding="utf-8")
    (tmp_path / "source.toml").write_text("[spec", encoding="utf-8")
    error = expect_error(sc_compose.report_render_many(
        tmp_path, id="cause", glob=pattern, template="template.html.j2", output_dir="out"
    ), code)
    assert type(error) is sc_compose.ScError
    assert error.class_name == {"ERR_ARGUMENT": "ARGUMENT", "ERR_CONFIG_PARSE": "CONFIG"}[code]
    assert error.code == code

    def cause_messages(causes: list[dict]) -> list[str]:
        return [message for cause in causes for message in
                [cause["message"], *cause_messages(cause.get("cause", []))]]

    chain = [error.message, *cause_messages(error.cause)]
    assert len(chain) > 1
    for cause in chain[1:]:
        assert "\n".join(chain).count(cause) == 1, chain
