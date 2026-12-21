from __future__ import annotations

from datetime import datetime
import json
from pathlib import Path
import os
import shutil

import pytest
import sc_compose

from _cli import cli_payload as _cli_payload
from _cli import cli_run as _cli_run


OPERATIONS = ["init", "smoke", "index", "verify", "many", "catalog", "finalize", "spec", "publish"]


def _write(root: Path, path: str, text: str) -> None:
    target = root / path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(text.encode("utf-8"))


def _smoke(root: Path, executable: Path) -> dict:
    return _cli_payload(executable, "reports", "smoke", "--root", str(root), "--fixture", "reports/smoke/reference-template.html.j2", "--vars", "reports/smoke/sample-vars.json", "--json")


def _compare(result, expected: dict, class_name: str) -> None:
    assert type(result).__name__ == class_name
    actual = {key: getattr(result, key) for key in expected}
    if "produced_at" in expected:
        datetime.fromisoformat(actual.pop("produced_at").replace("Z", "+00:00"))
        datetime.fromisoformat(expected["produced_at"].replace("Z", "+00:00"))
        expected = {key: value for key, value in expected.items() if key != "produced_at"}
    if "manifest" in expected:
        actual_manifest = dict(actual["manifest"])
        expected_manifest = dict(expected["manifest"])
        datetime.fromisoformat(actual_manifest.pop("generated_at").replace("Z", "+00:00"))
        datetime.fromisoformat(expected_manifest.pop("generated_at").replace("Z", "+00:00"))
        actual["manifest"] = actual_manifest
        expected = {**expected, "manifest": expected_manifest}
    assert actual == expected


@pytest.mark.parametrize("operation", OPERATIONS)
def test_reports_cli_parity(tmp_path: Path, operation: str, sc_compose_cli: Path) -> None:
    root = tmp_path / "workspace"
    root.mkdir()
    initialized = _cli_payload(sc_compose_cli, "reports", "init", "--root", str(root), "--json")
    if operation == "init":
        original = {path.relative_to(root).as_posix(): path.read_bytes() for path in (root / "reports").rglob("*") if path.is_file()}
        shutil.rmtree(root / "reports")
        result = sc_compose.reports_init(root)
        _compare(result, initialized, "ReportsInitResult")
        assert {path.relative_to(root).as_posix(): path.read_bytes() for path in (root / "reports").rglob("*") if path.is_file()} == original
    elif operation == "smoke":
        result = sc_compose.reports_smoke(root, fixture=Path("reports/smoke/reference-template.html.j2"), vars=Path("reports/smoke/sample-vars.json"))
        rendered = (root / result.entrypoint).read_bytes()
        _compare(result, _smoke(root, sc_compose_cli), "ReportsSmokeResult")
        assert result.warnings == []
        assert (root / result.entrypoint).read_bytes() == rendered
    elif operation == "index":
        result = sc_compose.reports_index(root)
        _compare(result, _cli_payload(sc_compose_cli, "reports", "index", "--root", str(root), "--json"), "ReportIndex")
    elif operation == "verify":
        _smoke(root, sc_compose_cli)
        result = sc_compose.reports_verify(root)
        _compare(result, _cli_payload(sc_compose_cli, "reports", "verify", "--root", str(root), "--json"), "ReportVerifyResult")
    elif operation == "catalog":
        result = sc_compose.report_catalog(root)
        _compare(result, _cli_payload(sc_compose_cli, "report-catalog", "--root", str(root), "--json"), "ReportCatalog")
    elif operation == "many":
        _write(root, "reports/templates/panel.html.j2", "<article>{{ metadata.title }}|{{ body }}</article>\n")
        _write(root, "inputs/b.txt", "# title: Bravo\nbravo body\n")
        _write(root, "inputs/a.txt", "# title: Alpha\nalpha body\n")
        result = sc_compose.report_render_many(root, id="panels", glob="inputs/*.txt", output_dir=Path("reports/latest/panels"), template="reports/templates/panel.html.j2")
        rendered = {path: (root / path).read_bytes() for path in result.generated_outputs}
        expected = _cli_payload(sc_compose_cli, "report-render-many", "--root", str(root), "--id", "panels", "--glob", "inputs/*.txt", "--output-dir", "reports/latest/panels", "--template", "reports/templates/panel.html.j2", "--json")
        _compare(result, expected, "RenderManyResult")
        assert {path: (root / path).read_bytes() for path in result.generated_outputs} == rendered
    elif operation == "finalize":
        _write(root, "reports/latest/custom/index.html", "<p>café</p>\n")
        result = sc_compose.reports_finalize(root, report_id="custom", kind="custom", entrypoint=Path("reports/latest/custom/index.html"), artifacts=[Path("reports/latest/custom/index.html")])
        expected = _cli_payload(sc_compose_cli, "reports", "finalize", "--root", str(root), "--report-id", "custom", "--kind", "custom", "--entrypoint", "reports/latest/custom/index.html", "--artifact", "reports/latest/custom/index.html", "--json")
        _compare(result, expected, "MaterializedReport")
        assert (root / result.entrypoint).read_bytes() == "<p>café</p>\n".encode()
    elif operation == "spec":
        _write(root, "spec.toml", '[spec]\nkind = "state_machine"\nid = "states"\ntitle = "States"\n[[states]]\nid = "accepted"\n[[states]]\nid = "done"\nterminal = true\n[[transitions]]\nfrom = "accepted"\nto = "done"\nevent = "finish"\n')
        result = sc_compose.reports_render_spec(root, spec_path=Path("spec.toml"))
        rendered = (root / result.entrypoint).read_bytes()
        expected = _cli_payload(sc_compose_cli, "reports", "render-spec", "--root", str(root), "--spec", "spec.toml", "--json")
        _compare(result, expected, "ReportsSmokeResult")
        assert (root / result.entrypoint).read_bytes() == rendered
    elif operation == "publish":
        _smoke(root, sc_compose_cli)
        result = sc_compose.reports_publish_manifest(root)
        _compare(result, _cli_payload(sc_compose_cli, "reports", "publish-manifest", "--root", str(root), "--json"), "PublishManifestResult")
    with pytest.raises(AttributeError):
        result.unexpected_field = True


def test_report_failures_keep_cli_codes(tmp_path: Path, sc_compose_cli: Path) -> None:
    _cli_payload(sc_compose_cli, "reports", "init", "--root", str(tmp_path), "--json")
    with pytest.raises(sc_compose.ScComposeError) as caught:
        sc_compose.reports_verify(tmp_path)
    output = _cli_run(sc_compose_cli, "reports", "verify", "--root", str(tmp_path), "--json")
    assert output.returncode != 0
    assert caught.value.code == json.loads(output.stdout)["diagnostics"][0]["code"] == "ERR_ARGUMENT"
    with pytest.raises(sc_compose.ScComposeError) as missing:
        sc_compose.report_render_many(tmp_path, id="none", glob="*.txt", output_dir="out")
    assert missing.value.code == "ERR_ARGUMENT"
    assert missing.value.recovery_hints == ["Pass `template selector` as a non-empty selector."]
    assert not (tmp_path / "out").exists()
    with pytest.raises(sc_compose.ScComposeError) as conflicting:
        sc_compose.report_render_many(tmp_path, id="both", glob="*.txt", output_dir="out", template="one", family="two")
    assert conflicting.value.code == "ERR_ARGUMENT"


def test_reports_smoke_uses_configured_allowed_roots(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sc_compose_cli: Path
) -> None:
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__"):
            monkeypatch.delenv(key, raising=False)
    root = tmp_path / "workspace"
    peer = tmp_path / "peer"
    root.mkdir()
    peer.mkdir()
    _cli_payload(sc_compose_cli, "reports", "init", "--root", str(root), "--json")
    _write(peer, "shared.md", "Shared café\n")
    _write(root, ".sc/sc-compose.toml", f'[allowed_roots]\npeer = "{peer.as_posix()}"\n')
    _write(root, "main.j2", "@<../peer/shared.md>\n")
    _write(root, "vars.json", "{}")
    result = sc_compose.reports_smoke(root, fixture="main.j2", vars="vars.json")
    rendered = (root / result.entrypoint).read_bytes()
    expected = _cli_payload(sc_compose_cli, "reports", "smoke", "--root", str(root), "--fixture", "main.j2", "--vars", "vars.json", "--json")
    _compare(result, expected, "ReportsSmokeResult")
    assert (root / result.entrypoint).read_bytes() == rendered
    assert b"Shared caf" in rendered



def test_reports_smoke_creates_missing_output_directory(tmp_path: Path) -> None:
    _write(tmp_path, "main.j2", "plain body")
    _write(tmp_path, "vars.json", "{}")
    assert not (tmp_path / "reports/latest/smoke").exists()
    result = sc_compose.reports_smoke(tmp_path, fixture="main.j2", vars="vars.json")
    assert (tmp_path / result.entrypoint).read_bytes() == b"plain body"
    assert (tmp_path / result.metadata).is_file()


def test_reports_write_failure_keeps_render_error(tmp_path: Path, sc_compose_cli: Path) -> None:
    _write(tmp_path, "main.j2", "plain body")
    _write(tmp_path, "vars.json", "{}")
    _write(tmp_path, "reports/latest/smoke", "blocking output directory")
    with pytest.raises(sc_compose.ScRenderError) as caught:
        sc_compose.reports_smoke(tmp_path, fixture="main.j2", vars="vars.json")
    output = _cli_run(sc_compose_cli, "reports", "smoke", "--root", str(tmp_path), "--fixture", "main.j2", "--vars", "vars.json", "--json")
    assert output.returncode != 0
    assert caught.value.code == json.loads(output.stdout)["diagnostics"][0]["code"] == "ERR_RENDER_WRITE"
    assert isinstance(caught.value.__cause__, Exception)
    assert str(caught.value.__cause__)


def test_report_catalog_error_message_is_the_context_and_the_cause_holds_the_detail(tmp_path: Path) -> None:
    with pytest.raises(sc_compose.ScComposeError) as caught:
        sc_compose.report_catalog(tmp_path)
    assert type(caught.value) is sc_compose.ScComposeError
    assert caught.value.code == "ERR_IO"
    assert caught.value.message == "failed to load the report catalog"
    cause = caught.value.__cause__
    assert isinstance(cause, Exception)
    assert str(cause) == f"I/O failed: failed to access {tmp_path / 'reports/catalog/reports.toml'}"
    assert isinstance(cause.__cause__, FileNotFoundError)


def test_reports_output_directory_error_matches_cli(tmp_path: Path, sc_compose_cli: Path) -> None:
    (tmp_path / "reports").write_text("not a directory", encoding="utf-8")
    output = _cli_run(sc_compose_cli, "reports", "init", "--root", str(tmp_path), "--json")
    assert output.returncode == 2
    assert json.loads(output.stdout)["diagnostics"][0]["code"] == "ERR_RENDER_WRITE"
    with pytest.raises(sc_compose.ScRenderError) as caught:
        sc_compose.reports_init(tmp_path)
    assert type(caught.value) is sc_compose.ScRenderError
    assert caught.value.code == "ERR_RENDER_WRITE"


def test_reports_init_write_cause_appears_once(tmp_path: Path) -> None:
    (tmp_path / "reports").write_text("not a directory", encoding="utf-8")
    with pytest.raises(sc_compose.ScRenderError) as caught:
        sc_compose.reports_init(tmp_path)
    cause = caught.value.__cause__
    messages = [str(caught.value)]
    while cause is not None:
        messages.append(str(cause))
        last_cause = cause
        cause = cause.__cause__
    assert len(messages) > 1
    assert ": ".join(messages).count(str(last_cause)) == 1
