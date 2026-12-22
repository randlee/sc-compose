"""Defaults and protocol compatibility for pack, report, and renderer routes."""

from collections import UserDict
from pathlib import Path

import sc_compose


def test_report_finalize_defaults_accept_omission_none_and_explicit_values(tmp_path: Path) -> None:
    entrypoint = Path("reports/latest/defaults/index.html")
    (tmp_path / entrypoint).parent.mkdir(parents=True)
    (tmp_path / entrypoint).write_text("report", encoding="utf-8")
    defaults = {"status": "pass", "artifacts": (), "archive": False}
    observed = []
    for options in ({}, dict.fromkeys(defaults), defaults):
        result = sc_compose.reports_finalize(
            tmp_path, report_id="defaults", kind="custom", entrypoint=entrypoint, **options
        )
        observed.append((result.status, result.artifacts, result.archived_artifacts))
    expected = (
        "pass",
        [entrypoint.as_posix(), "reports/latest/defaults/report.json"],
        [],
    )
    assert observed == [expected, expected, expected]
    assert (tmp_path / entrypoint).read_text(encoding="utf-8") == "report"


def test_report_smoke_archive_default_accepts_omission_none_and_false(tmp_path: Path) -> None:
    sc_compose.reports_init(tmp_path)
    (tmp_path / "fixture.j2").write_text("hello {{ name }}", encoding="utf-8")
    (tmp_path / "vars.json").write_text('{"name": "world"}', encoding="utf-8")
    observed = []
    for options in ({}, {"archive": None}, {"archive": False}):
        result = sc_compose.reports_smoke(
            tmp_path, fixture="fixture.j2", vars="vars.json", **options
        )
        observed.append((result.status, result.entrypoint, result.artifacts, result.archived_artifacts))
        assert "hello world" in (tmp_path / result.entrypoint).read_text(encoding="utf-8")
    assert observed[0] == observed[1] == observed[2]
    assert observed[0][3] == []


def test_report_spec_archive_default_accepts_omission_none_and_false(tmp_path: Path) -> None:
    sc_compose.reports_init(tmp_path)
    (tmp_path / "spec.toml").write_text(
        '[spec]\nkind = "state_machine"\nid = "defaults"\ntitle = "Defaults"\n'
        '[[states]]\nid = "accepted"\n[[states]]\nid = "done"\nterminal = true\n'
        '[[transitions]]\nfrom = "accepted"\nto = "done"\nevent = "finish"\n',
        encoding="utf-8",
    )
    observed = []
    for options in ({}, {"archive": None}, {"archive": False}):
        result = sc_compose.reports_render_spec(tmp_path, spec_path="spec.toml", **options)
        observed.append((result.status, result.entrypoint, result.artifacts, result.archived_artifacts))
        assert (tmp_path / result.entrypoint).is_file()
    assert observed[0] == observed[1] == observed[2]
    assert observed[0][3] == []


def test_renderer_preserves_mapping_protocol_and_custom_delimiters() -> None:
    renderer = sc_compose.Renderer.with_delimiters("[[", "]]")
    context = UserDict({"name": "world"})
    assert renderer.render("hello [[ name ]]", context) == "hello world"
    assert renderer.render_named("named", "hello [[ name ]]", context) == "hello world"
