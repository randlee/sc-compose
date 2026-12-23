"""The shared fuzz runner must classify evidence without timing-dependent tests."""
from __future__ import annotations

import importlib
import json
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

FUZZ = Path(__file__).resolve().parents[1] / "fuzz"
sys.path.insert(0, str(FUZZ))
import harness  # noqa: E402
import run  # noqa: E402


def _case_snapshot(cases):
    return [(case.id, case.files, case.args, case.python, case.baseline, case.skip_reason) for case in cases]


def test_shape_oracles_reject_raised_exceptions_and_invalid_envelopes(tmp_path):
    shape = importlib.import_module("probes.shape")
    def result(exit_code, document):
        return harness.Result(exit_code, json.dumps(document).encode(), b"", tmp_path)

    assert shape._wheel_oracle(result(1, {})) is not None
    assert shape._wheel_oracle(result(0, {"ok": False, "code": "ERR_CONFIG_PARSE"})) is None
    error = {"severity": "error", "code": "ERR_CONFIG_PARSE"}
    assert shape._envelope_oracle(result(0, {"schema_version": "1", "payload": {"body": "x"}, "diagnostics": [error]})) is not None
    assert shape._envelope_oracle(result(3, {"schema_version": "1", "payload": {"body": "x"}, "diagnostics": [error]})) is not None
    assert shape._envelope_oracle(result(0, {"schema_version": "1", "payload": {"body": "x"}, "diagnostics": []})) is None
    assert shape._envelope_oracle(result(3, {"schema_version": "1", "payload": {}, "diagnostics": [error]})) is None


def test_shape_json_options_follow_render_and_use_an_oracle():
    shape = importlib.import_module("probes.shape")
    cases = shape.cases(7, 0)
    assert all(case.args[:1] != ["--json"] for case in cases)
    json_cases = [case for case in cases if "-json-" in case.id]
    assert len(json_cases) == 151
    assert all(case.args[:2] == ["render", "--json"] and not case.baseline and case.oracle is shape._envelope_oracle for case in json_cases)


def test_all_installed_probes_are_seed_deterministic(tmp_path):
    for number in range(12):
        (tmp_path / f"template-{number}.md.j2").write_text(f"Hello {number}: {{{{ name }}}}\n")
    (tmp_path / "fixture.json.j2").write_text('{"value": {{ value | tojson }}}')
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    subprocess.run(["git", "-C", str(tmp_path), "config", "user.email", "tester@example.invalid"], check=True)
    subprocess.run(["git", "-C", str(tmp_path), "config", "user.name", "Fuzz Fixture"], check=True)
    subprocess.run(["git", "-C", str(tmp_path), "add", "."], check=True)
    subprocess.run(["git", "-C", str(tmp_path), "commit", "-qm", "fixture"], check=True)
    commit = subprocess.run(["git", "-C", str(tmp_path), "rev-parse", "HEAD"], check=True,
                            capture_output=True, text=True).stdout.strip()
    roots = [{"name": "fixture", "path": str(tmp_path), "commit": commit}]
    for name in run.modules():
        module = importlib.import_module(f"probes.{name}")
        make = (lambda seed: module.cases_from_roots(seed, 8, roots)) if name == "corpus" else (lambda seed: module.cases(seed, 8))
        first = _case_snapshot(make(17))
        assert first == _case_snapshot(make(17)), name
        assert first != _case_snapshot(make(18)), name


def _fake_cli(path: Path, code: int, text: str):
    path.write_text(f"#!{sys.executable}\nimport sys\nif '--version' in sys.argv: print('fake 1'); sys.exit(0)\nprint({text!r})\nsys.exit({code})\n")
    path.chmod(0o755)
    return path


def test_missing_corpus_git_root_is_a_blocking_error(tmp_path):
    cli = _fake_cli(tmp_path / "cli", 0, "ok")
    root = tmp_path / "not-git"
    root.mkdir()
    roots_file = tmp_path / "roots.json"
    roots_file.write_text(json.dumps([{"name": "missing-root", "path": str(root), "commit": "deadbeef"}]))
    out = tmp_path / "out"
    status = run.main(["--head-cli", str(cli), "--base-cli", str(cli), "--seed", "7",
                       "--cases", "0", "--probe", "corpus", "--roots", str(roots_file),
                       "--out", str(out)])
    report = json.loads((out / "corpus.json").read_text())
    assert status == 2
    assert report["data"]["status"] == "not run"
    assert "missing-root" in report["error"]


def _run_with_probe(tmp_path, monkeypatch, case, head_code=0, head_text="head", base_code=0, base_text="base"):
    head = _fake_cli(tmp_path / "head", head_code, head_text)
    base = _fake_cli(tmp_path / "base", base_code, base_text)
    monkeypatch.setattr(run, "modules", lambda: ["shape"])
    original = run.importlib.import_module
    monkeypatch.setattr(run.importlib, "import_module", lambda name: SimpleNamespace(cases=lambda _seed, _count: [case]) if name == "probes.shape" else original(name))
    out = tmp_path / "out"
    exit_code = run.main(["--head-cli", str(head), "--base-cli", str(base), "--seed", "7", "--cases", "0", "--probe", "shape", "--out", str(out)])
    return exit_code, json.loads((out / "shape.json").read_text())


def test_different_head_output_is_one_candidate(tmp_path, monkeypatch):
    status, report = _run_with_probe(tmp_path, monkeypatch, harness.Case("one", {}, []))
    assert status == 1
    assert report["data"]["summary"]["candidates"] == 1
    assert report["data"]["findings"][0]["reproduction_count"] == 3


def test_unsupported_baseline_is_void(tmp_path, monkeypatch):
    status, report = _run_with_probe(tmp_path, monkeypatch, harness.Case("one", {}, []), base_code=3, base_text="Usage: old")
    assert status == 0
    assert report["data"]["summary"]["void"] == 1
    assert report["data"]["findings"] == []


def test_baseline_configuration_error_is_not_void(tmp_path, monkeypatch):
    status, report = _run_with_probe(tmp_path, monkeypatch, harness.Case("one", {}, []),
                                     base_code=3, base_text="configuration error")
    assert status == 0
    assert report["data"]["summary"]["void"] == 0
    assert report["data"]["findings"] == []


def test_unstable_candidate_is_inconclusive(tmp_path):
    case = harness.Case("one", {}, [], baseline=False, oracle=lambda _: "bad")
    target = harness.Target(Path("head"), tmp_path)
    outputs = iter([b"one", b"two", b"one"])
    report = harness.run_probe("shape", [case], 7, target, target,
                               runner=lambda _case, _target, _timeout: harness.Result(0, next(outputs), b"", tmp_path))
    assert report["data"]["summary"]["inconclusive"] == 1
    assert report["data"]["findings"][0]["status"] == "inconclusive"


def test_timeout_is_a_candidate_with_injected_runner(tmp_path):
    case = harness.Case("timeout", {}, [], baseline=False)
    target = harness.Target(Path("head"), tmp_path)
    report = harness.run_probe("shape", [case], 7, target, target,
                               runner=lambda _case, _target, _timeout: harness.Result(None, b"", b"", tmp_path))
    assert report["data"]["summary"]["candidates"] == 1
    assert report["data"]["findings"][0]["observed"]["exit"] is None


def test_corpus_without_roots_is_not_run(tmp_path):
    cli = _fake_cli(tmp_path / "cli", 0, "ok")
    out = tmp_path / "out"
    status = run.main(["--head-cli", str(cli), "--base-cli", str(cli), "--seed", "7", "--cases", "1", "--probe", "corpus", "--out", str(out)])
    report = json.loads((out / "corpus.json").read_text())
    assert status == 2
    assert report["data"]["status"] == "not run"
    assert report["data"]["cases_run"] == 0
    assert report["data"]["fixed_oracles"]["cases_run"] == 2


def test_all_without_roots_reports_missing_corpus_and_correct_exit_codes(tmp_path, monkeypatch):
    head = _fake_cli(tmp_path / "head", 0, "head")
    base = _fake_cli(tmp_path / "base", 0, "base")
    monkeypatch.setattr(run, "modules", lambda: ["corpus", "shape", "template"])
    fixed = []
    shape = []
    fail = False

    def cases(_seed, _count):
        if fail:
            raise RuntimeError("probe failed")
        return shape

    original = run.importlib.import_module
    def module(name):
        if name == "probes.corpus":
            return SimpleNamespace(fixed_cases=lambda: fixed)
        if name == "probes.shape":
            return SimpleNamespace(cases=cases)
        if name == "probes.template":
            return SimpleNamespace(cases=lambda _seed, _count: shape if fail else [])
        return original(name)

    monkeypatch.setattr(run.importlib, "import_module", module)
    def execute():
        out = tmp_path / "out"
        code = run.main(["--head-cli", str(head), "--base-cli", str(base), "--seed", "7",
                         "--cases", "0", "--probe", "all", "--out", str(out)])
        return code, json.loads((out / "suite.json").read_text())

    code, suite = execute()
    assert code == 0
    assert suite["probes"]["corpus"]["status"] == "not run"
    assert suite["probes"]["corpus"]["fixed_oracles"]["candidates"] == 0
    shape.append(harness.Case("different", {}, []))
    assert execute()[0] == 1
    fail = True
    assert execute()[0] == 2
    shape.clear()
    assert execute()[0] == 2
    fail = False
    fixed.append(harness.Case("fixed-failure", {}, [], baseline=False, oracle=lambda _: "bad"))
    code, suite = execute()
    assert code == 1
    assert suite["probes"]["corpus"]["fixed_oracles"]["candidates"] == 1


def test_python_without_interpreter_is_skipped(tmp_path):
    target = harness.Target(Path("head"), tmp_path)
    report = harness.run_probe("boundary", [harness.Case("python", {}, [], python="print(1)")], 1, target, target,
                               runner=lambda *_: (_ for _ in ()).throw(AssertionError("must not run")))
    assert report["data"]["cases_run"] == 0
    assert report["data"]["summary"]["skipped"] == 1


def test_toml_cases_are_counted_as_skipped_without_tomllib(tmp_path, monkeypatch):
    beads = importlib.import_module("probes.beads")
    monkeypatch.setattr(beads, "_toml_parser_available", lambda: False)
    cases = [case for case in beads.cases(7, 0) if case.id.startswith("toml-")]
    target = harness.Target(Path("head"), tmp_path)
    report = harness.run_probe("beads", cases, 7, target, target,
                               runner=lambda *_: (_ for _ in ()).throw(AssertionError("TOML case ran")))
    assert report["data"]["summary"]["skipped"] == len(cases) == 7
    assert report["data"]["cases_run"] == 0


def test_normalizes_timestamps_and_directories_for_reproduction(tmp_path):
    case = harness.Case("panic", {}, [], baseline=False)
    target = harness.Target(Path("head"), tmp_path)
    results = iter([harness.Result(101, f"{tmp_path / str(i)} 2026-12-22T09:00:0{i}Z".encode(), b"", tmp_path / str(i)) for i in range(3)])
    report = harness.run_probe("shape", [case], 7, target, target, runner=lambda *_: next(results))
    assert report["data"]["summary"]["candidates"] == 1
    assert report["data"]["findings"][0]["reproduction_count"] == 3


def test_normalizes_elapsed_receipt_time_without_hiding_other_changes(tmp_path):
    first = b'{"elapsed_ms": 11, "exit_status": 0}'
    different_time = b'{"elapsed_ms": 927, "exit_status": 0}'
    different_result = b'{"elapsed_ms": 927, "exit_status": 1}'
    assert harness.normalize(first, tmp_path) == harness.normalize(different_time, tmp_path)
    assert harness.normalize(first, tmp_path) != harness.normalize(different_result, tmp_path)


def test_each_execution_has_isolated_files_and_home(tmp_path):
    cli = _fake_cli(tmp_path / "cli", 0, "ok")
    target = harness.Target(cli, tmp_path / "cases")
    case = harness.Case("files", {"nested/input.txt": "example"}, ["@DIR"])
    first, second = harness.execute(case, target, 5), harness.execute(case, target, 5)
    assert first.directory != second.directory
    for result in (first, second):
        assert (result.directory / "nested/input.txt").read_text() == "example"
        assert (result.directory / ".home").is_dir()
        assert result.exit == 0


def test_parent_escape_is_refused(tmp_path):
    import pytest
    cli = _fake_cli(tmp_path / "cli", 0, "ok")
    with pytest.raises(ValueError, match="unsafe case path"):
        harness.execute(harness.Case("escape", {"../outside": "bad"}, []), harness.Target(cli, tmp_path / "cases"), 5)
    assert not (tmp_path / "outside").exists()


def test_changed_oracle_result_is_inconclusive_even_if_output_matches(tmp_path):
    reasons = iter(["bad", None, "bad"])
    case = harness.Case("unstable-oracle", {}, [], baseline=False, oracle=lambda _: next(reasons))
    target = harness.Target(Path("head"), tmp_path)
    report = harness.run_probe("shape", [case], 1, target, target,
                               runner=lambda *_: harness.Result(0, b"same", b"", tmp_path))
    assert report["data"]["summary"]["inconclusive"] == 1
    assert report["data"]["findings"][0]["reproduction_count"] == 2


def test_python_interpreter_symlink_is_preserved(tmp_path, monkeypatch):
    import pytest
    cli = _fake_cli(tmp_path / "cli", 0, "ok")
    interpreter = tmp_path / "interpreter"
    interpreter.write_text('#!/bin/sh\nprintf "%s\\n" "$0"\n')
    interpreter.chmod(0o755)
    link = tmp_path / "python-link"
    try:
        link.symlink_to(interpreter)
    except OSError as error:
        pytest.skip(f"symlinks unavailable: {error}")
    monkeypatch.setattr(run, "modules", lambda: ["shape"])
    original = run.importlib.import_module
    monkeypatch.setattr(run.importlib, "import_module", lambda name: SimpleNamespace(cases=lambda _seed, _count: []) if name == "probes.shape" else original(name))
    out = tmp_path / "out"
    status = run.main(["--head-cli", str(cli), "--base-cli", str(cli), "--head-python", str(link),
                       "--seed", "7", "--cases", "0", "--probe", "shape", "--out", str(out)])
    assert status == 0
    assert json.loads((out / "suite.json").read_text())["head_python"]["version"] == str(link.absolute())


def test_unavailable_python_wheel_stops_before_probes(tmp_path, monkeypatch, capsys):
    cli = _fake_cli(tmp_path / "cli", 0, "ok")
    interpreter = tmp_path / "bad-python"
    interpreter.write_text(f"#!{sys.executable}\nimport sys\nprint('wheel missing', file=sys.stderr)\nsys.exit(1)\n")
    interpreter.chmod(0o755)
    monkeypatch.setattr(run, "modules", lambda: ["shape"])
    out = tmp_path / "out"
    status = run.main(["--head-cli", str(cli), "--base-cli", str(cli), "--head-python", str(interpreter),
                       "--seed", "7", "--cases", "0", "--probe", "shape", "--out", str(out)])
    assert status == 2
    assert "--head-python cannot import sc_compose: wheel missing" in capsys.readouterr().err
    assert not (out / "shape.json").exists()
