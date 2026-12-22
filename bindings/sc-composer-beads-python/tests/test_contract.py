from __future__ import annotations

import builtins
import inspect
import json
import os
import shutil
import stat
import subprocess
import sys
from pathlib import Path

import pytest

import sc_composer_beads as beads


REPOSITORY_ROOT = Path(__file__).resolve().parents[3]
FIXTURE_ROOT = Path(__file__).resolve().parent / "fixtures"
GRAPH_FIXTURE_ROOT = FIXTURE_ROOT / "graph"
CLI_BUILD_HANG_GUARD_SECONDS = 30 * 60
BD_INIT_HANG_GUARD_SECONDS = 5 * 60
PINNED_FIXTURE_HANG_GUARD_SECONDS = 10 * 60
PINNED_FIXTURE_CHILD_ENV = "SC_COMPOSER_BEADS_PINNED_FIXTURE_CHILD"


class _PinnedFixtureTimeout(RuntimeError):
    code = "BEADS_FIXTURE_TIMEOUT"
    stage = "preview_pour"


def _run_pinned_fixture_child(command, environment, *, run=subprocess.run):
    try:
        return run(
            command, cwd=REPOSITORY_ROOT, env=environment, capture_output=True,
            text=True, timeout=PINNED_FIXTURE_HANG_GUARD_SECONDS, check=False,
        )
    except subprocess.TimeoutExpired as error:
        raise _PinnedFixtureTimeout(
            f"{_PinnedFixtureTimeout.code} stage={_PinnedFixtureTimeout.stage}: "
            f"pinned Beads fixture exceeded its {PINNED_FIXTURE_HANG_GUARD_SECONDS}s "
            f"failure-only deadline; stdout={error.stdout!r}; stderr={error.stderr!r}"
        ) from error


def test_pinned_fixture_deadline_is_typed_and_does_not_retry():
    calls = []

    def expired(command, **options):
        calls.append((command, options))
        raise subprocess.TimeoutExpired(command, options["timeout"], output="before", stderr="blocked")

    with pytest.raises(_PinnedFixtureTimeout) as caught:
        _run_pinned_fixture_child(["controlled-child"], {}, run=expired)
    assert caught.value.code == "BEADS_FIXTURE_TIMEOUT"
    assert caught.value.stage == "preview_pour"
    assert isinstance(caught.value.__cause__, subprocess.TimeoutExpired)
    assert "before" in str(caught.value) and "blocked" in str(caught.value)
    assert len(calls) == 1
    assert calls[0][1]["timeout"] == PINNED_FIXTURE_HANG_GUARD_SECONDS


def _run_cli_with_failure_output(command: list[str], *, purpose: str, **options):
    """Keep a stalled CLI child diagnosable without retrying it."""
    try:
        return subprocess.run(command, **options)
    except subprocess.TimeoutExpired as error:
        pytest.fail(
            f"{purpose} exceeded its {options.get('timeout')}s hang guard; "
            f"stdout={error.stdout!r}; stderr={error.stderr!r}"
        )


def test_cli_timeout_reports_child_output_without_retrying(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls = []

    def stalled(command, **options):
        calls.append(command)
        raise subprocess.TimeoutExpired(
            command,
            options["timeout"],
            output="child stdout",
            stderr="child stderr",
        )

    monkeypatch.setattr(subprocess, "run", stalled)
    with pytest.raises(pytest.fail.Exception) as failure:
        _run_cli_with_failure_output(
            ["sc-compose", "bead", "render"],
            purpose="prebuilt CLI",
            check=True,
            capture_output=True,
            text=True,
            timeout=120,
        )

    assert "child stdout" in str(failure.value)
    assert "child stderr" in str(failure.value)
    assert calls == [["sc-compose", "bead", "render"]]


def _init_bd(executable: Path, directory: Path) -> None:
    """Bound a hung setup without asserting normal execution speed."""
    try:
        subprocess.run(
            [executable, "init"], cwd=directory, check=True, capture_output=True,
            timeout=BD_INIT_HANG_GUARD_SECONDS,
        )
    except subprocess.TimeoutExpired as exc:
        pytest.fail(
            f"bd init hit the {BD_INIT_HANG_GUARD_SECONDS}s failure-only hang guard; "
            f"stdout={exc.stdout!r}; stderr={exc.stderr!r}"
        )


def test_bd_init_timeout_reports_captured_output(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    def stalled_init(command, **options):
        assert options["timeout"] == BD_INIT_HANG_GUARD_SECONDS
        raise subprocess.TimeoutExpired(command, options["timeout"], output=b"waiting", stderr=b"locked")

    monkeypatch.setattr(subprocess, "run", stalled_init)
    with pytest.raises(pytest.fail.Exception) as failure:
        _init_bd(Path("bd"), tmp_path)
    assert "waiting" in str(failure.value) and "locked" in str(failure.value)


def _resolve_sc_compose_cli() -> Path:
    """Resolve a supplied binary, or build once before the parity test runs."""
    supplied = os.environ.get("SC_COMPOSE_TEST_CLI")
    if supplied:
        executable = Path(supplied).resolve()
        if not executable.is_file():
            pytest.fail(f"SC_COMPOSE_TEST_CLI is not a prebuilt executable: {executable}")
        return executable
    # Cold builds have no speed assertion. This generous deadline only bounds
    # a hung setup (for example a held Cargo lock or a stalled registry).
    try:
        built = subprocess.run(
            ["cargo", "build", "-j", "2", "-p", "sc-compose", "--bin", "sc-compose", "--message-format=json"],
            cwd=REPOSITORY_ROOT, check=True, capture_output=True, text=True,
            timeout=CLI_BUILD_HANG_GUARD_SECONDS,
        )
    except subprocess.TimeoutExpired as exc:
        pytest.fail(
            f"CLI setup cargo build hit the {CLI_BUILD_HANG_GUARD_SECONDS}s failure-only hang guard: {exc}. "
            "Inspect Cargo target locks and registry/network access, or supply SC_COMPOSE_TEST_CLI "
            f"from a separate build step. stdout={exc.stdout!r}; stderr={exc.stderr!r}"
        )
    artifacts = [json.loads(line) for line in built.stdout.splitlines() if line.startswith("{")]
    executables = [Path(item["executable"]) for item in artifacts
                   if item.get("reason") == "compiler-artifact" and item.get("executable")
                   and item["target"]["name"] == "sc-compose"]
    assert len(executables) == 1, f"expected one CLI build artifact, got {executables}"
    return executables[0]


@pytest.fixture(scope="session")
def sc_compose_cli() -> Path:
    return _resolve_sc_compose_cli()


def test_cli_setup_timeout_reports_the_cause_without_waiting(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("SC_COMPOSE_TEST_CLI", raising=False)
    calls = []

    def stalled_build(command, **options):
        calls.append(command)
        assert options["timeout"] >= 600, "setup needs a generous hang guard"
        raise subprocess.TimeoutExpired(
            command, options["timeout"], output="waiting for target lock", stderr="registry request pending"
        )

    monkeypatch.setattr(subprocess, "run", stalled_build)
    with pytest.raises(pytest.fail.Exception) as failure:
        _resolve_sc_compose_cli()
    message = str(failure.value)
    assert "waiting for target lock" in message and "registry request pending" in message
    assert len(calls) == 1, "a stalled build must fail without retrying"


def test_cli_setup_supplied_binary_does_not_start_cargo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    executable = tmp_path / "prebuilt-cli"
    executable.touch()
    monkeypatch.setenv("SC_COMPOSE_TEST_CLI", str(executable))

    def unexpected_build(*_args, **_options):
        pytest.fail("a supplied prebuilt CLI must bypass Cargo entirely")

    monkeypatch.setattr(subprocess, "run", unexpected_build)
    assert _resolve_sc_compose_cli() == executable.resolve()


def _write_revision_bd(root: Path, *, scenario: str = "policy") -> tuple[Path, Path, Path]:
    """Run the same closed revision fixture as the Rust CLI tests, on every OS."""
    runner = REPOSITORY_ROOT / "crates/test-support/fake_revision_bd.py"
    config = root / "revision-bd.json"
    trace = root / "trace"
    config.write_text(json.dumps({"trace": str(trace), "scenario": scenario}), encoding="utf-8")
    executable = root / ("fake-revision-bd.cmd" if os.name == "nt" else "fake-revision-bd")
    if os.name == "nt":
        executable.write_text(
            f'@echo off\r\n"{sys.executable}" "{runner}" --config "{config}" %*\r\nexit /b %errorlevel%\r\n',
            encoding="utf-8", newline="",
        )
    else:
        executable.symlink_to(runner)
    return executable, config, trace


def _write_fake_bd(root: Path) -> tuple[Path, Path]:
    """Create the closed fake Beads runner used for cross-surface receipts."""
    trace = root / "bd-trace.txt"
    active_registry = root / ".beads"
    if os.name == "nt":
        executable = root / "fake-bd.cmd"
        registry = active_registry.as_posix()
        executable.write_text(
            "@echo off\r\n"
            "setlocal\r\n"
            'set "stage=%~1"\r\n'
            f'echo %stage%>>"{trace}"\r\n'
            'if /I "%stage%"=="where" (\r\n'
            f'  echo {{"path":"{registry}"}}\r\n'
            "  exit /b 0\r\n"
            ")\r\n"
            "exit /b 0\r\n",
            encoding="utf-8",
            newline="",
        )
    else:
        executable = root / "fake-bd"
        executable.write_text(
            "#!/bin/sh\n"
            f"printf '%s\\n' \"$1\" >> '{trace}'\n"
            'if [ "$1" = "where" ]; then\n'
            f"  printf '%s\\n' '{{\"path\":\"{active_registry}\"}}'\n"
            "fi\n",
            encoding="utf-8",
        )
        executable.chmod(executable.stat().st_mode | stat.S_IXUSR)
    return executable, trace


def _request(root: Path, executable: Path, *, operation: str = "validate") -> beads.BeadComposeRequest:
    templates = root / "templates"
    templates.mkdir(exist_ok=True)
    template = templates / "toml-workflow.formula.toml.j2"
    shutil.copy2(FIXTURE_ROOT / template.name, template)
    output = root / ".beads" / "formulas" / "toml-workflow.formula.toml"
    output.parent.mkdir(parents=True, exist_ok=True)
    return beads.BeadComposeRequest.create(
        root,
        template,
        output,
        {
            "project": {"name": "sc-compose", "notes": "Python contract fixture"},
            "reviewers": [{"id": "ada", "name": "Ada"}],
        },
        operation=operation,
        formula_name="toml-workflow",
        bead_variables={"release_name": "1.5.0"},
        bd_executable=executable,
    )


def test_import_surface_exposes_versioned_beads_contract() -> None:
    assert beads.BEADS_SCHEMA_V1 == "sc-compose/beads/v1"
    assert beads.BeadOperation.VALIDATE == "validate"
    assert beads.PourAuthorization.CREATE_PERSISTENT_BEADS == "CreatePersistentBeads"
    assert beads.BeadOperation.PREVIEW_ATTACH == "preview_attach"
    assert beads.BeadOperation.ATTACH == "attach"
    assert {
        "BEADS_GRAPH_PARENT_NOT_FOUND": beads.BEADS_GRAPH_PARENT_NOT_FOUND,
        "BEADS_GRAPH_ID_INVALID": beads.BEADS_GRAPH_ID_INVALID,
        "BEADS_GRAPH_SCOPE_MISMATCH": beads.BEADS_GRAPH_SCOPE_MISMATCH,
        "BEADS_GRAPH_FORMULA_UNSUPPORTED": beads.BEADS_GRAPH_FORMULA_UNSUPPORTED,
        "BEADS_GRAPH_RELATION_INVALID": beads.BEADS_GRAPH_RELATION_INVALID,
        "BEADS_GRAPH_CONFLICT": beads.BEADS_GRAPH_CONFLICT,
        "BEADS_GRAPH_EDGE_CONFLICT": beads.BEADS_GRAPH_EDGE_CONFLICT,
        "BEADS_GRAPH_EDGE_MISSING": beads.BEADS_GRAPH_EDGE_MISSING,
        "BEADS_GRAPH_READ_FAILED": beads.BEADS_GRAPH_READ_FAILED,
        "BEADS_GRAPH_APPLY_FAILED": beads.BEADS_GRAPH_APPLY_FAILED,
        "BEADS_GRAPH_APPLY_UNCONFIRMED": beads.BEADS_GRAPH_APPLY_UNCONFIRMED,
    } == {
        "BEADS_GRAPH_PARENT_NOT_FOUND": "BEADS_GRAPH_PARENT_NOT_FOUND",
        "BEADS_GRAPH_ID_INVALID": "BEADS_GRAPH_ID_INVALID",
        "BEADS_GRAPH_SCOPE_MISMATCH": "BEADS_GRAPH_SCOPE_MISMATCH",
        "BEADS_GRAPH_FORMULA_UNSUPPORTED": "BEADS_GRAPH_FORMULA_UNSUPPORTED",
        "BEADS_GRAPH_RELATION_INVALID": "BEADS_GRAPH_RELATION_INVALID",
        "BEADS_GRAPH_CONFLICT": "BEADS_GRAPH_CONFLICT",
        "BEADS_GRAPH_EDGE_CONFLICT": "BEADS_GRAPH_EDGE_CONFLICT",
        "BEADS_GRAPH_EDGE_MISSING": "BEADS_GRAPH_EDGE_MISSING",
        "BEADS_GRAPH_READ_FAILED": "BEADS_GRAPH_READ_FAILED",
        "BEADS_GRAPH_APPLY_FAILED": "BEADS_GRAPH_APPLY_FAILED",
        "BEADS_GRAPH_APPLY_UNCONFIRMED": "BEADS_GRAPH_APPLY_UNCONFIRMED",
    }


def _stub_string_constants(class_name: str) -> dict[str, str]:
    stub = Path(beads.__file__).with_name("_native.pyi").read_text(encoding="utf-8")
    lines = stub.splitlines()
    class_header = f"class {class_name}:"
    start = lines.index(class_header) + 1
    constants: dict[str, str] = {}
    for line in lines[start:]:
        if line and not line.startswith(" "):
            break
        declaration = line.strip()
        if ": str" not in declaration:
            continue
        name = declaration.split(":", maxsplit=1)[0]
        if name.isupper():
            constants[name] = name.lower()
    return constants


@pytest.mark.parametrize("class_name", ["BeadOperation", "BeadStage"])
def test_wire_constants_match_stub_names_and_values(class_name: str) -> None:
    native_class = getattr(beads, class_name)
    actual = {
        name: getattr(native_class, name)
        for name in dir(native_class)
        if name.isupper()
    }
    assert actual == _stub_string_constants(class_name)


def test_scerror_preserves_native_document_contract() -> None:
    error = beads.BeadComposeReceipt.from_json("{}")
    assert type(error) is beads.ScError
    assert not isinstance(error, BaseException)
    assert error.code == "BEADS_RECEIPT_DESERIALIZATION_FAILED"
    assert str(error) == error.message
    document = json.loads(error.to_json())
    assert document["code"] == error.code
    assert document["message"] == error.message
    assert document["details"] == error.details
    assert document["hints"] == error.hints
    assert document["cause"] == error.cause
    assert error.details["stage"] == "receipt"
    for attribute in ("code", "message", "details", "hints", "cause"):
        with pytest.raises(AttributeError):
            setattr(error, attribute, "changed")
    detached = error.details
    detached["stage"] = "changed"
    assert error.details["stage"] == "receipt"


@pytest.mark.parametrize(
    ("name", "pour_mode", "outcome_code"),
    [
        ("receipt-graph-pour.json", "graph", None),
        ("receipt-registry.json", "registry", None),
        ("receipt-conflict.json", "graph", beads.BEADS_GRAPH_CONFLICT),
        ("receipt-edge-missing.json", "graph", beads.BEADS_GRAPH_EDGE_MISSING),
    ],
)
def test_graph_receipt_fixtures_remain_json_contracts(
    name: str, pour_mode: str, outcome_code: str | None
) -> None:
    fixture = json.loads((GRAPH_FIXTURE_ROOT / name).read_text(encoding="utf-8"))
    receipt = beads.BeadComposeReceipt.from_json(json.dumps(fixture))

    assert receipt.to_json() == fixture
    assert receipt.pour_mode == pour_mode
    assert receipt.graph == fixture.get("graph")
    if outcome_code is not None:
        assert receipt.outcome.code == outcome_code


def test_request_getters_expose_parent_ref_and_relations(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)
    request = beads.BeadComposeRequest.create(
        tmp_path,
        tmp_path / "template.formula.toml.j2",
        tmp_path / "output.formula.toml",
        {},
        bd_executable=executable,
        parent="comp-parent",
        ref="attach-ref",
        relations=[
            {"from": "step:child", "to": "bead:comp-dependency", "type": "blocks"}
        ],
    )

    assert request.parent == "comp-parent"
    assert request.ref == "attach-ref"
    assert request.relations == [
        {"from": "step:child", "to": "bead:comp-dependency", "type": "blocks"}
    ]

    empty_request = beads.BeadComposeRequest.create(
        tmp_path,
        tmp_path / "template.formula.toml.j2",
        tmp_path / "output.formula.toml",
        {},
        bd_executable=executable,
    )
    assert empty_request.parent is None
    assert empty_request.ref is None
    assert empty_request.relations == []
    assert empty_request.pour_authorization is None


def test_pour_authorization_getter_returns_the_stored_token(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)
    request = beads.BeadComposeRequest.create(
        tmp_path,
        tmp_path / "template.formula.toml.j2",
        tmp_path / "output.formula.toml",
        {},
        bd_executable=executable,
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )

    assert request.pour_authorization == beads.PourAuthorization.CREATE_PERSISTENT_BEADS


def test_receipt_decode_errors_have_a_receipt_code_and_stage() -> None:
    raised = beads.BeadComposeReceipt.from_json("{}")
    assert type(raised) is beads.ScError

    assert raised.code == "BEADS_RECEIPT_DESERIALIZATION_FAILED"
    assert raised.details["stage"] == "receipt"


@pytest.mark.parametrize("name", ["render", "validate", "preview_pour", "pour", "preview_attach", "attach"])
def test_operation_names_preserve_the_wire_contract(tmp_path: Path, name: str) -> None:
    request = beads.BeadComposeRequest.create(
        tmp_path, tmp_path / "template.j2", tmp_path / "output.toml", {}, operation=name
    )
    fixture = json.loads((GRAPH_FIXTURE_ROOT / "receipt-registry.json").read_text(encoding="utf-8"))
    fixture["operation"] = name

    receipt = beads.BeadComposeReceipt.from_json(json.dumps(fixture))

    assert request.operation == getattr(beads.BeadOperation, name.upper()) == name
    assert receipt.operation == receipt.to_json()["operation"] == name


@pytest.mark.parametrize("name", ["render", "validate", "resolve_active_registry", "preview_pour", "pour", "preview_attach", "attach"])
@pytest.mark.parametrize("kind", ["succeeded", "skipped", "failed"])
def test_stage_names_and_outcomes_preserve_the_wire_contract(name: str, kind: str) -> None:
    fixture = json.loads((GRAPH_FIXTURE_ROOT / "receipt-registry.json").read_text(encoding="utf-8"))
    fixture["stages"] = [{
        "stage": name, "argv": [], "exit_status": None, "elapsed_ms": 0,
        "stdout_excerpt": "", "stderr_excerpt": "",
        "outcome": {kind: {"code": "test-code"}} if kind == "failed" else kind,
    }]

    receipt = beads.BeadComposeReceipt.from_json(json.dumps(fixture))

    assert receipt.stages[0].stage == getattr(beads.BeadStage, name.upper()) == name
    assert receipt.stages[0].outcome.kind == kind
    assert receipt.stages[0].outcome.code == ("test-code" if kind == "failed" else None)
    assert receipt.to_json() == fixture


@pytest.mark.parametrize("kind", ["succeeded", "refused", "failed"])
def test_receipt_outcome_names_preserve_the_wire_contract(kind: str) -> None:
    fixture = json.loads((GRAPH_FIXTURE_ROOT / "receipt-registry.json").read_text(encoding="utf-8"))
    fixture["outcome"] = kind if kind == "succeeded" else {kind: {"code": "test-code"}}

    receipt = beads.BeadComposeReceipt.from_json(json.dumps(fixture))

    assert receipt.outcome.kind == kind
    assert receipt.outcome.code == (None if kind == "succeeded" else "test-code")
    assert receipt.to_json() == fixture


@pytest.mark.parametrize("name", ["", "unknown", "preview-attach", "Render"])
def test_unknown_operation_preserves_the_request_error(tmp_path: Path, name: str) -> None:
    raised = beads.BeadComposeRequest.create(
            tmp_path, tmp_path / "template.j2", tmp_path / "output.toml", {}, operation=name
        )
    assert type(raised) is beads.ScError

    assert raised.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.details["stage"] == "request"
    if name == "unknown":
        assert "preview_repour" in raised.message


def test_cyclic_compose_variables_return_an_argument_error_in_child() -> None:
    code = """\
import sc_composer_beads as b
x = []
x.append(x)
error = b.BeadComposeRequest.create('.', '.', '.', {'cycle': x})
assert type(error) is b.ScError and error.code == 'ERR_ARGUMENT', error
assert error.details['argument']['name'] == 'compose_variables'
assert 'Circular reference' in str(error.cause), error.cause
print('typed-cycle-rejected')
"""
    completed = _run_cli_with_failure_output(
        [sys.executable, "-c", code], purpose="cyclic request child", cwd=REPOSITORY_ROOT,
        capture_output=True, text=True, check=False,
        timeout=PINNED_FIXTURE_HANG_GUARD_SECONDS,
    )
    assert completed.returncode == 0, (
        f"cycle child exited {completed.returncode}; "
        f"stdout={completed.stdout!r}; stderr={completed.stderr!r}"
    )
    assert completed.stdout.strip() == "typed-cycle-rejected"


@pytest.mark.parametrize("failure", ["import", "loads"])
def test_graph_receipt_conversion_failures_raise_bead_compose_error(
    monkeypatch: pytest.MonkeyPatch, failure: str
) -> None:
    wire = (GRAPH_FIXTURE_ROOT / "receipt-graph-pour.json").read_text(encoding="utf-8")
    message = f"injected graph JSON {failure} failure"
    if failure == "import":
        original_import = builtins.__import__

        def fail_json_import(name: str, *args: object, **kwargs: object) -> object:
            if name == "json":
                raise ImportError(message)
            return original_import(name, *args, **kwargs)

        monkeypatch.setattr(builtins, "__import__", fail_json_import)
    else:
        def fail_json_loads(*args: object, **kwargs: object) -> object:
            raise ValueError(message)

        monkeypatch.setattr(json, "loads", fail_json_loads)

    exception_type = ImportError if failure == "import" else ValueError
    with pytest.raises(exception_type, match=message):
        beads.BeadComposeReceipt.from_json(wire)


def test_validate_and_preview_preserve_stage_receipts(tmp_path: Path) -> None:
    executable, trace = _write_fake_bd(tmp_path)

    validated = beads.validate(_request(tmp_path, executable))
    previewed = beads.preview_pour(_request(tmp_path, executable), render_by="bd")

    assert validated.operation == "validate"
    assert [stage.stage for stage in validated.stages] == ["render", "validate"]
    assert validated.stages[-1].argv[1] == "cook"
    assert validated.outcome.kind == "succeeded"
    assert [stage.stage for stage in previewed.stages] == [
        "render",
        "validate",
        "resolve_active_registry",
        "preview_pour",
    ]
    assert previewed.stages[-1].argv[1:3] == ["mol", "pour"]
    assert previewed.stages[-1].argv[-2:] == ["--var", "release_name=1.5.0"]
    assert trace.read_text(encoding="utf-8").splitlines() == ["cook", "cook", "where", "mol"]


def test_python_and_cli_preview_receipts_have_the_same_stages(tmp_path: Path, sc_compose_cli: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)
    request = _request(tmp_path, executable, operation="preview_pour")
    request_path = tmp_path / "request.json"
    request_path.write_text(
        json.dumps(
            {
                "schema": request.schema,
                "operation": request.operation,
                "working_directory": request.working_directory,
                "template": request.template,
                "rendered_formula": request.rendered_formula,
                "compose_variables": request.compose_variables,
                "formula_name": request.formula_name,
                "bead_variables": request.bead_variables,
                "bd_executable": request.bd_executable,
                "pour_authorization": request.pour_authorization,
            }
        ),
        encoding="utf-8",
    )

    python_receipt = beads.preview_pour(request)
    completed = _run_cli_with_failure_output(
        [
                str(sc_compose_cli),
                "bead",
                "preview-pour",
                "--request",
                str(request_path),
                "--json",
        ],
        purpose="prebuilt CLI",
        cwd=REPOSITORY_ROOT,
        check=True,
        capture_output=True,
        text=True,
        timeout=120,
    )
    cli_receipt = json.loads(completed.stdout)["payload"]
    assert cli_receipt["operation"] == python_receipt.operation
    assert [stage["stage"] for stage in cli_receipt["stages"]] == [
        stage.stage for stage in python_receipt.stages
    ]
    assert cli_receipt["outcome"] == python_receipt.outcome.kind


@pytest.mark.parametrize("dry_run", [False, True])
def test_pour_formula_matches_direct_cli_contract(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    sc_compose_cli: Path,
    dry_run: bool,
) -> None:
    fake_bd, trace = _write_fake_bd(tmp_path)
    bd_name = "bd.cmd" if os.name == "nt" else "bd"
    active_registry = json.dumps({"path": str(tmp_path / ".beads")})
    cooked_formula = json.dumps(
        {"formula": "demo", "type": "workflow", "steps": [{"id": "build", "title": "Build phase-z"}]}
    )
    created_ids = json.dumps(
        {"ids": {"_root": "proj-1", "step:build": "proj-1.chain-build"}}
    )
    if os.name == "nt":
        fake_bd.write_text(
            "@echo off\r\n"
            'if /I "%~1"=="where" echo '
            f"{active_registry}"
            "\r\n"
            'if /I "%~1"=="formula" echo []\r\n'
            'if /I "%~1"=="cook" echo '
            f"{cooked_formula}"
            "\r\n"
            'if /I "%~1"=="create" echo '
            f"{created_ids}"
            "\r\n"
            f'echo %~1>>"{trace}"\r\n',
            encoding="utf-8",
            newline="",
        )
    else:
        fake_bd.write_text(
            "#!/bin/sh\n"
            f"printf '%s\\n' \"$1\" >> '{trace}'\n"
            f"if [ \"$1\" = where ]; then printf '%s' '{active_registry}'; fi\n"
            "if [ \"$1\" = formula ]; then printf '%s' '[]'; fi\n"
                f"if [ \"$1\" = cook ]; then printf '%s' '{cooked_formula}'; fi\n"
                f"if [ \"$1\" = create ]; then printf '%s' '{created_ids}'; fi\n",
            encoding="utf-8",
        )
        fake_bd.chmod(fake_bd.stat().st_mode | stat.S_IXUSR)
    shutil.copy2(fake_bd, tmp_path / bd_name)
    monkeypatch.setenv("PATH", f"{tmp_path}{os.pathsep}{os.environ.get('PATH', '')}")
    if os.name == "nt":
        # Rust's Windows PATH search does not resolve .cmd via PATHEXT. Use the
        # existing config override for both the direct wheel call and CLI.
        monkeypatch.setenv("SC_COMPOSE__BD_EXECUTABLE", str(tmp_path / bd_name))
    monkeypatch.chdir(tmp_path)
    (tmp_path / ".beads" / "formulas").mkdir(parents=True)
    formula = tmp_path / ".beads" / "formulas" / "demo.formula.toml.j2"
    formula.write_text(
        'formula = "demo"\nversion = 1\ntype = "workflow"\n'
        "[vars.plan]\nrequired = true\n"
        '[[steps]]\nid = "build"\ntitle = "Build {{ plan }}"\n',
        encoding="utf-8",
    )
    variables = {"plan": "phase-z"}

    wheel_object = beads.pour_formula(
        formula, variables=variables, dry_run=dry_run,
        render_by="sc-compose", strict=False, allow_uncommitted=False,
    )
    wheel_receipt = wheel_object.to_json()
    arguments = [
        str(sc_compose_cli), "bead", "pour", "demo",
        "--var", "plan=phase-z", "--json",
    ]
    if dry_run:
        arguments.append("--dry-run")
    completed = _run_cli_with_failure_output(
        arguments,
        purpose="prebuilt CLI",
        cwd=tmp_path,
        check=True,
        capture_output=True,
        text=True,
        timeout=120,
    )
    cli_receipt = json.loads(completed.stdout)["payload"]
    assert wheel_object.error is None
    assert wheel_receipt.get("ephemeral_paths", []) == wheel_object.ephemeral_paths
    assert wheel_receipt.get("ephemeral_paths", []) == cli_receipt.get("ephemeral_paths", [])

    def normalize_staging_path(value: str) -> str:
        path = Path(value)
        if path.parent.name.startswith(".sc-compose-pour-"):
            return str(path.parent.with_name(".sc-compose-pour") / path.name)
        return value

    def comparable(receipt: dict[str, object]) -> dict[str, object]:
        stages = receipt["stages"]
        assert isinstance(stages, list)
        return {
            "schema": receipt["schema"],
            "operation": receipt["operation"],
            "rendered_formula": normalize_staging_path(receipt["rendered_formula"]),
            "outcome": receipt["outcome"],
            "pour_mode": receipt["pour_mode"],
            "stages": [
                {
                    key: [
                        normalize_staging_path(argument) for argument in value
                    ]
                    if key == "argv" and isinstance(value, list)
                    else value
                    for key, value in stage.items()
                    if key != "elapsed_ms"
                }
                for stage in stages
            ],
        }

    assert comparable(wheel_receipt) == comparable(cli_receipt)


@pytest.mark.parametrize("different_cwd", [False, True])
def test_python_and_cli_render_use_the_same_configured_peer_root(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, sc_compose_cli: Path, different_cwd: bool
) -> None:
    home = tmp_path / "home"
    root = tmp_path / "work"
    peer = tmp_path / "peer"
    for directory in (home, root, peer):
        directory.mkdir()
    config = root / ".sc" / "sc-compose.toml"
    config.parent.mkdir()
    config.write_text(f'[allowed_roots]\npeer = "{peer.as_posix()}"\n', encoding="utf-8")
    template = root / "input.formula.toml.j2"
    template.write_text("@<../peer/shared.j2>\n", encoding="utf-8")
    (peer / "shared.j2").write_text('title = "peer content"\n', encoding="utf-8")
    for key in list(os.environ):
        if key.startswith("SC_COMPOSE__") or key in {
            "SC_COMPOSE_DATA_DIR", "SC_COMPOSE_TEMPLATE_DIR", "SC_LOG_ROOT"
        }:
            monkeypatch.delenv(key, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))

    cli_cwd = tmp_path if different_cwd else root
    monkeypatch.chdir(cli_cwd)
    effective = beads.load_allowed_roots(root)
    assert effective.roots == [{
        "name": "peer",
        "path": str(peer.resolve()),
        "source": f"project:{config}",
    }]
    request = beads.BeadComposeRequest.create(
        root,
        template,
        root / "output.formula.toml",
        {},
        operation="render",
    )
    python_receipt = beads.render(request)
    request_path = root / "request.json"
    request_path.write_text(
        json.dumps(
            {
                "schema": request.schema,
                "operation": request.operation,
                "working_directory": request.working_directory,
                "template": request.template,
                "rendered_formula": request.rendered_formula,
                "compose_variables": request.compose_variables,
                "formula_name": request.formula_name,
                "bead_variables": request.bead_variables,
            }
        ),
        encoding="utf-8",
    )
    completed = _run_cli_with_failure_output(
        [str(sc_compose_cli), "bead", "render", "--request", str(request_path), "--json"],
        purpose="prebuilt CLI",
        cwd=cli_cwd,
        check=True,
        capture_output=True,
        text=True,
        timeout=120,
    )
    cli_receipt = json.loads(completed.stdout)["payload"]
    assert cli_receipt["operation"] == python_receipt.operation
    assert cli_receipt["rendered_formula"] == python_receipt.rendered_formula
    assert cli_receipt["outcome"] == python_receipt.outcome.kind
    assert [stage["stage"] for stage in cli_receipt["stages"]] == [
        stage.stage for stage in python_receipt.stages
    ]


def test_pour_formula_rejects_misspelled_keyword() -> None:
    with pytest.raises(TypeError):
        beads.pour_formula("x", dryrun=True)


def _assert_argument(value: object, name: str, expected: str, given: str) -> None:
    assert type(value) is beads.ScError
    assert (value.code, value.class_name) == ("ERR_ARGUMENT", "ARGUMENT")
    assert value.details["argument"] == {"name": name, "expected": expected, "given": given}


def test_pour_formula_returns_an_argument_error_for_invalid_variables() -> None:
    _assert_argument(
        beads.pour_formula("x", variables={1: 2}),
        "variables",
        "a mapping of strings to strings",
        "dict",
    )


def test_pour_formula_rejects_non_bool_dry_run() -> None:
    _assert_argument(beads.pour_formula("x", dry_run="bad"), "dry_run", "a bool", "str")


def test_pour_refuses_before_starting_the_runner(tmp_path: Path) -> None:
    executable, trace = _write_fake_bd(tmp_path)

    raised = beads.pour(_request(tmp_path, executable, operation="pour"))
    assert type(raised) is beads.ScError

    assert raised.code == "BEADS_POUR_AUTH_REQUIRED"
    assert not trace.exists()


def test_execute_preserves_the_request_operation(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    receipt = beads.execute(_request(tmp_path, executable, operation="preview_pour"))

    assert receipt.operation == "preview_pour"
    assert receipt.stages[-1].stage == "preview_pour"
    assert receipt.error is None
    assert receipt.ephemeral_paths == []
    assert "error" not in receipt.to_json()
    assert "ephemeral_paths" not in receipt.to_json()


def test_compose_variables_reject_unsupported_python_values(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)
    value = beads.BeadComposeRequest.create(tmp_path, tmp_path / "template.toml.j2", tmp_path / "output.toml", {"unsupported": {1, 2, 3}}, bd_executable=executable)
    _assert_argument(value, "compose_variables", "a JSON-compatible value", "dict")


def test_compose_variables_reject_non_string_object_keys(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)
    value = beads.BeadComposeRequest.create(tmp_path, tmp_path / "template.toml.j2", tmp_path / "output.toml", {"nested": {1: "value"}}, bd_executable=executable)
    _assert_argument(value, "compose_variables", "a JSON-compatible value", "dict")


def test_compose_variables_that_are_not_a_mapping_return_an_argument_error(tmp_path: Path) -> None:
    value = beads.BeadComposeRequest.create(tmp_path, tmp_path / "t.j2", tmp_path / "o.toml", [1])
    _assert_argument(value, "compose_variables", "a mapping of strings to JSON-compatible values", "list")


_REVISION_FUNCTIONS = {
    "execute": (), "render": (), "validate": (), "preview_attach": (), "attach": (),
    "preview_pour": ("root",), "pour": ("root", "dry_run"),
    "repour": ("root", "dry_run", "allow_uncommitted"),
    "preview_repour": ("root", "allow_uncommitted"),
}
_WRONG = {
    "request": (object(), "a BeadComposeRequest", "object"),
    "render_by": (1, "a str", "int"), "strict": ("yes", "a bool", "str"),
    "root": (1, "a str", "int"), "dry_run": (None, "a bool", "NoneType"),
    "allow_uncommitted": ("yes", "a bool", "str"),
}

_CREATE_WRONG = {
    **dict.fromkeys(
        ("working_directory", "template", "rendered_formula", "bd_executable"),
        (1, "a path-like value", "int"),
    ),
    "compose_variables": ([1], "a mapping of strings to JSON-compatible values", "list"),
    **dict.fromkeys(
        ("operation", "formula_name", "pour_authorization", "parent", "ref", "schema"),
        (1, "a str", "int"),
    ),
    "bead_variables": (1, "a mapping of strings to strings", "int"),
    "relations": ({1}, "a JSON-compatible value", "set"),
}

_ARGUMENT_CASES = [
    ("create", name, *wrong)
    for name, wrong in _CREATE_WRONG.items()
] + [
    (name, parameter, *_WRONG[parameter])
    for name, extra in _REVISION_FUNCTIONS.items()
    for parameter in ("request", "render_by", "strict", *extra)
] + [
    ("pour_formula", "formula", 1, "a path-like value", "int"),
    ("pour_formula", "variables", 1, "a mapping of strings to strings", "int"),
    ("pour_formula", "root", 1, "a path-like value", "int"),
    ("pour_formula", "dry_run", "bad", "a bool", "str"),
    ("pour_formula", "render_by", 1, "a str", "int"),
    ("pour_formula", "strict", 1, "a bool", "int"),
    ("pour_formula", "allow_uncommitted", 1, "a bool", "int"),
    ("load_allowed_roots", "start", 1, "a path-like value", "int"),
]


@pytest.mark.parametrize(("function", "parameter", "wrong", "expected", "given"), _ARGUMENT_CASES)
def test_public_functions_return_argument_errors_for_wrong_types(
    tmp_path: Path, function: str, parameter: str, wrong: object, expected: str, given: str
) -> None:
    executable, trace = _write_fake_bd(tmp_path)
    request = _request(tmp_path, executable)
    if function == "create":
        arguments = {
            "working_directory": tmp_path, "template": tmp_path / "template.toml.j2",
            "rendered_formula": tmp_path / "output.toml", "compose_variables": {},
            "bd_executable": executable,
        }
        arguments[parameter] = wrong
        value = beads.BeadComposeRequest.create(**arguments)
    elif function == "pour_formula":
        arguments = {"formula": "x"}
        arguments[parameter] = wrong
        value = beads.pour_formula(**arguments)
    elif function == "load_allowed_roots":
        value = beads.load_allowed_roots(**{parameter: wrong})
    elif parameter == "request":
        value = getattr(beads, function)(wrong)
    else:
        value = getattr(beads, function)(request, **{parameter: wrong})
    _assert_argument(value, parameter, expected, given)
    assert not trace.exists()


def test_keyboard_interrupt_from_an_argument_still_raises(tmp_path: Path) -> None:
    class Interrupting:
        def __fspath__(self) -> str:
            raise KeyboardInterrupt

    with pytest.raises(KeyboardInterrupt):
        beads.BeadComposeRequest.create(Interrupting(), tmp_path, tmp_path, {})


def test_missing_argument_still_raises_type_error() -> None:
    with pytest.raises(TypeError):
        beads.render()


def test_attach_request_fields_reach_the_rust_graph_plan(tmp_path: Path) -> None:
    cooked = {
        "schema_version": 1,
        "formula": "release",
        "type": "workflow",
        "steps": [
            {"id": "build", "title": "Build"},
            {"id": "verify", "title": "Verify"},
        ],
    }
    responses = {
        "cook": cooked,
        "show": [{"id": "proj-100"}, {"id": "proj-200"}],
        "create": {},
    }
    if os.name == "nt":
        executable = tmp_path / "fake-graph-bd.cmd"
        executable.write_text(
            "@echo off\r\n"
            + "".join(
                f'if /I "%~1"=="{command}" (echo {json.dumps(response)} & exit /b 0)\r\n'
                for command, response in responses.items()
            )
            + "exit /b 1\r\n",
            encoding="utf-8",
            newline="",
        )
    else:
        executable = tmp_path / "fake-graph-bd"
        executable.write_text(
            '#!/bin/sh\ncase "$1" in\n'
            + "".join(
                f"{command}) printf '%s\\n' '{json.dumps(response)}';;\n"
                for command, response in responses.items()
            )
            + "*) exit 1;;\nesac\n",
            encoding="utf-8",
        )
        executable.chmod(executable.stat().st_mode | stat.S_IXUSR)
    template = tmp_path / "release.formula.json.j2"
    template.write_text(json.dumps(cooked), encoding="utf-8")
    request = beads.BeadComposeRequest.create(
        tmp_path,
        template,
        tmp_path / "release.formula.json",
        {},
        operation="preview_attach",
        parent="proj-100",
        ref="release_1",
        relations=[
            {"from": "step:verify", "to": "step:build", "type": "blocks"},
            {"from": "step:build", "to": "bead:proj-200", "type": "related"},
        ],
        bd_executable=executable,
    )

    receipt = beads.execute(request)

    assert receipt.operation == "preview_attach"
    assert receipt.outcome.kind == "succeeded"
    assert receipt.graph["parent"] == "proj-100"
    assert receipt.graph["ref"] == "release_1"
    assert receipt.graph["ids"] == {
        "build": "proj-100.release_1-build",
        "verify": "proj-100.release_1-verify",
    }
    edges = {(edge["from"], edge["to"], edge["type"]) for edge in receipt.graph["edges"]}
    assert ("proj-100.release_1-verify", "proj-100.release_1-build", "blocks") in edges
    assert ("proj-100.release_1-build", "proj-200", "related") in edges
    assert receipt.stages[-1].argv[1] == "create"
    assert "--dry-run" in receipt.stages[-1].argv


@pytest.mark.parametrize(
    ("parent", "reference"),
    [(parent, "release_1") for parent in ["", " ", "invalid parent", "bad\tparent", "bad\nparent", "bad\rparent"]]
    + [("proj-100", "invalid.ref")],
)
def test_attach_request_rejects_invalid_parent_and_ref(
    tmp_path: Path, parent: str, reference: str
) -> None:
    raised = beads.BeadComposeRequest.create(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {},
            operation="preview_attach",
            parent=parent,
            ref=reference,
        )
    assert type(raised) is beads.ScError

    assert raised.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.details["stage"] == "validate"
    if parent != "proj-100":
        assert {key: value for key, value in raised.details.items() if key not in {"rule", "stage"}} == {'field': 'bead', 'value': parent}
        assert isinstance(raised.details["rule"], str)
    else:
        assert {key: value for key, value in raised.details.items() if key not in {"rule", "stage"}} == {'field': 'ref', 'value': reference}
        assert isinstance(raised.details["rule"], str)



@pytest.mark.parametrize(
    "relation, expected_code",
    [
        ({"from": "root", "to": "bead:parent", "type": "blocks"}, "BEADS_RELATION_ENDPOINT_INVALID"),
        ({"from": "step:build", "to": "", "type": "blocks"}, "BEADS_RELATION_ENDPOINT_INVALID"),
        ({"from": "step:build", "to": "bead:child", "type": "unknown"}, "BEADS_REQUEST_DESERIALIZATION_FAILED"),
    ],
)
def test_relations_reject_malformed_endpoints_and_unknown_types(
    tmp_path: Path, relation: dict[str, str], expected_code: str
) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    raised = beads.BeadComposeRequest.create(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {},
            relations=[relation],
            bd_executable=executable,
        )
    assert type(raised) is beads.ScError

    assert raised.code == expected_code
    assert raised.details["stage"] == "request"


@pytest.mark.parametrize("value", [float("nan"), float("inf"), -float("inf")])
def test_compose_variables_reject_non_finite_floats(tmp_path: Path, value: float) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    raised = beads.BeadComposeRequest.create(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {"value": value},
            bd_executable=executable,
        )
    assert type(raised) is beads.ScError

    assert raised.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.details["stage"] == "request"


@pytest.mark.skipif(
    "BD_EXECUTABLE" not in os.environ,
    reason="the pinned Beads executable is configured by the CI wheel job",
)
def test_installed_wheel_runs_the_pinned_beads_fixture(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, isolated_home: Path) -> None:
    """Exercise the installed wheel with the same canonical fixture as R.1/R.2."""
    if os.environ.get(PINNED_FIXTURE_CHILD_ENV) != "1":
        environment = os.environ.copy()
        environment[PINNED_FIXTURE_CHILD_ENV] = "1"
        completed = _run_pinned_fixture_child(
            [sys.executable, "-m", "pytest", "-q",
             f"{Path(__file__).resolve()}::test_installed_wheel_runs_the_pinned_beads_fixture"],
            environment,
        )
        assert completed.returncode == 0, (
            f"pinned fixture child failed with exit {completed.returncode}; "
            f"stdout={completed.stdout!r}; stderr={completed.stderr!r}"
        )
        return
    executable = Path(os.environ["BD_EXECUTABLE"])
    monkeypatch.setenv("BEADS_NO_DAEMON", "1")
    _init_bd(executable, tmp_path)

    receipt = beads.preview_pour(_request(tmp_path, executable, operation="preview_pour"))

    assert receipt.outcome.kind == "succeeded"
    assert [stage.stage for stage in receipt.stages] == [
        "render",
        "validate",
        "resolve_active_registry",
        "preview_pour",
    ]


def test_invalid_authorization_uses_stable_error_code(tmp_path: Path) -> None:
    output = tmp_path / "output.formula.toml"
    caught = beads.BeadComposeRequest.create(
            tmp_path,
            tmp_path / "template.formula.toml.j2",
            output,
            {},
            operation="pour",
            formula_name="workflow",
            pour_authorization="invalid",
        )
    assert type(caught) is beads.ScError
    assert caught.code == "BEADS_POUR_AUTH_INVALID"
    assert caught.details["stage"] == "request"
    assert not output.exists()


def test_identifier_refused_receipt_accepts_additive_canonical_error() -> None:
    fixture = json.loads((GRAPH_FIXTURE_ROOT / "receipt-conflict.json").read_text(encoding="utf-8"))
    fixture["outcome"] = {"refused": {"code": "BEADS_GRAPH_ID_INVALID"}}
    fixture["error"] = {
        "code": "BEADS_GRAPH_ID_INVALID",
        "message": "invalid ref `a.b`: ref is [A-Za-z0-9_-]{1,32}",
        "details": {"field": "ref", "value": "a.b", "rule": "ref is [A-Za-z0-9_-]{1,32}"},
    }
    receipt = beads.BeadComposeReceipt.from_json(json.dumps(fixture))
    assert receipt.to_json()["outcome"] == fixture["outcome"]
    assert receipt.outcome.code == beads.BEADS_GRAPH_ID_INVALID


@pytest.mark.parametrize("operation", ["render", "validate", "preview_pour", "pour"])
@pytest.mark.parametrize("name", ["café", "re g0", "a+b", "workflow"])
def test_constructor_keeps_legacy_formula_names_for_non_attach(tmp_path, operation, name) -> None:
    request = beads.BeadComposeRequest.create(
        tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {},
        operation=operation, formula_name=name,
    )
    assert request.formula_name == name


@pytest.mark.parametrize("operation", ["render", "validate", "preview_pour", "pour"])
def test_constructor_treats_empty_formula_name_as_absent_for_non_attach(tmp_path, operation) -> None:
    request = beads.BeadComposeRequest.create(
        tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {},
        operation=operation, formula_name="",
    )
    assert request.formula_name is None


@pytest.mark.parametrize("operation", ["attach", "preview_attach"])
@pytest.mark.parametrize("name", ["café", "a+b", ""])
def test_constructor_requires_portable_formula_name_for_attach(tmp_path, operation, name) -> None:
    raised = beads.BeadComposeRequest.create(
            tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {},
            operation=operation, parent="proj-1", ref="valid", formula_name=name,
        )
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.details["field"] == "formula"
    assert raised.details["value"] == name
    assert raised.details["rule"]


def test_receipt_exposes_missing_edges_without_to_json() -> None:
    fixture = json.loads((GRAPH_FIXTURE_ROOT / "receipt-edge-missing.json").read_text(encoding="utf-8"))
    edges = [
        {"from": "proj-1.release-verify", "to": "proj-1.release-build", "type": "blocks"},
        {"from": "proj-1.release-publish", "to": "proj-1.release-verify", "type": "validates"},
    ]
    fixture["missing_edges"] = edges
    receipt = beads.BeadComposeReceipt.from_json(json.dumps(fixture))
    assert receipt.missing_edges == edges
    assert receipt.to_json()["missing_edges"] == edges
    registry = json.loads((GRAPH_FIXTURE_ROOT / "receipt-registry.json").read_text(encoding="utf-8"))
    assert beads.BeadComposeReceipt.from_json(json.dumps(registry)).missing_edges == []


def test_python_render_modes_keep_literal_values_and_bd_placeholders(tmp_path: Path) -> None:
    executable, trace = _write_fake_bd(tmp_path)
    request = _request(tmp_path, executable, operation="render")
    advanced = beads.render(request)
    assert advanced.outcome.kind == "succeeded"
    rendered = Path(advanced.rendered_formula).read_text(encoding="utf-8")
    assert "1.5.0" in rendered
    assert "{{ release_name }}" not in rendered
    legacy = beads.render(request, render_by="bd")
    assert legacy.outcome.kind == "succeeded"
    assert "{{ release_name }}" in Path(legacy.rendered_formula).read_text(encoding="utf-8")
    assert not trace.exists()


def test_advanced_attach_authorization_and_variable_conflicts_write_nothing(tmp_path: Path) -> None:
    executable, trace = _write_fake_bd(tmp_path)
    template = tmp_path / "release.formula.toml.j2"
    template.write_text('formula = "release"\n', encoding="utf-8")
    destination = tmp_path / "release.formula.toml"
    unauthorized = beads.BeadComposeRequest.create(
        tmp_path, template, destination, {}, operation="attach", parent="proj-1", ref="release",
        bd_executable=executable,
    )
    raised = beads.attach(unauthorized)
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_POUR_AUTH_REQUIRED"
    assert not destination.exists() and not trace.exists()

    duplicate = beads.BeadComposeRequest.create(
        tmp_path, template, destination, {"name": "first"}, operation="preview_attach",
        parent="proj-1", ref="release", bead_variables={"name": "second"}, bd_executable=executable,
    )
    raised = beads.preview_attach(duplicate)
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_VARIABLE_KEY_DUPLICATE"
    assert not destination.exists() and not trace.exists()


def test_python_strict_is_explicit_and_schema_scoped(tmp_path: Path) -> None:
    template = tmp_path / "strict.formula.toml.j2"
    destination = tmp_path / "strict.formula.toml"
    template.write_text('---\nrequired_variables: []\n---\ntitle = "{{ value }}"\n', encoding="utf-8")
    request = beads.BeadComposeRequest.create(tmp_path, template, destination, {"value": "allowed"}, operation="render")
    assert beads.render(request).outcome.kind == "succeeded"
    assert beads.render(request, strict=True).outcome.kind == "failed"
    template.write_text('title = "{{ value }}"\n', encoding="utf-8")
    assert beads.render(request, strict=True).outcome.kind == "succeeded"


def test_repour_wire_values_and_additive_actions(tmp_path: Path) -> None:
    assert beads.BeadOperation.REPOUR == beads.BeadStage.REPOUR == "repour"
    request = beads.BeadComposeRequest.create(
        tmp_path, tmp_path / "template.formula.toml.j2", tmp_path / "formula.toml",
        {}, operation=beads.BeadOperation.REPOUR, parent="project-1",
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )
    assert request.operation == "repour"
    fixture = json.loads((GRAPH_FIXTURE_ROOT / "receipt-graph-pour.json").read_text(encoding="utf-8"))
    fixture["operation"] = "repour"
    fixture["graph"]["nodes"][0]["action"] = "updated"
    fixture["graph"]["nodes"][1]["action"] = "retained"
    result = beads.BeadComposeReceipt.from_json(json.dumps(fixture)).to_json()
    assert result["graph"]["nodes"][0]["action"] == "updated"
    assert result["graph"]["nodes"][1]["action"] == "retained"


def test_revision_preview_preserves_policy_error_and_changes(tmp_path: Path) -> None:
    executable, config, trace = _write_revision_bd(tmp_path)
    template = tmp_path / "sample.formula.toml.j2"
    template.write_text('formula = "sample"\n', encoding="utf-8")
    request = beads.BeadComposeRequest.create(
        tmp_path, template, tmp_path / "sample.formula.toml", {},
        formula_name="sample", bd_executable=executable, parent="proj-1",
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )
    conflict = beads.preview_pour(request)
    assert type(conflict) is beads.ScError
    assert conflict.code == beads.BEADS_GRAPH_CONFLICT
    assert conflict.details["reason"] == "plan_changed"
    assert "repour" in conflict.hints[-1]
    refused = beads.repour(request, dry_run=True)
    assert type(refused) is beads.ScError
    assert refused.code == beads.BEADS_GRAPH_DIRTY_UNKNOWN
    assert refused.details["reason"] == "unknown"
    assert "--allow-uncommitted" in refused.hints[-1]
    receipt = beads.preview_repour(request, allow_uncommitted=True)
    assert receipt.operation == "preview_repour"
    assert {"change": "add_node", "step": "build"} in receipt.graph["changes"]
    field = {"change": "field_change", "bead": "proj-1", "status": "open", "field": "title", "before": "old", "after": "sample"}
    assert field in receipt.graph["changes"]
    assert receipt.to_json()["graph"]["changes"] == receipt.graph["changes"]
    partial = beads.repour(request, allow_uncommitted=True)
    assert type(partial) is beads.ScError
    assert partial.code == beads.BEADS_GRAPH_APPLY_PARTIAL
    assert {"change": "add_node", "step": "build"} in partial.details["partial"]["applied"]
    assert field in partial.details["partial"]["pending"]
    detached = partial.details
    detached["partial"]["applied"].clear()
    assert partial.details["partial"]["applied"]
    assert "pending" in partial.details["partial"]
    assert "rerun" in partial.hints[-1]
    document = json.loads(partial.to_json())
    assert (document["code"], document["message"], document["details"]["stage"]) == (
        partial.code, partial.message, partial.details["stage"]
    )
    assert document["details"] == partial.details
    assert document["hints"] == partial.hints
    # Known-dirty apply refuses without writing; an explicit override reaches apply.
    trace.unlink()
    settings = json.loads(config.read_text(encoding="utf-8"))
    settings["sql"] = "dirty"
    config.write_text(json.dumps(settings), encoding="utf-8")
    dirty = beads.repour(request)
    assert type(dirty) is beads.ScError
    assert dirty.code == beads.BEADS_GRAPH_DIRTY
    assert "bd dolt commit" in dirty.hints[-1] and "--allow-uncommitted" in dirty.hints[-1]
    assert not any(line.startswith(("create ", "update ", "dep add ", "dep remove ")) for line in trace.read_text().splitlines())
    overridden = beads.repour(request, allow_uncommitted=True)
    assert type(overridden) is beads.ScError
    assert overridden.code == beads.BEADS_GRAPH_APPLY_PARTIAL
    assert any(line.startswith("create ") for line in trace.read_text().splitlines())
    # Validation failure occurs before any bead or dependency write.
    trace.unlink()
    settings["invalid"] = True
    config.write_text(json.dumps(settings), encoding="utf-8")
    invalid = beads.repour(request, allow_uncommitted=True)
    assert invalid.outcome.kind == "failed" and invalid.outcome.code == "BEADS_COOK_FAILED"
    assert invalid.graph is None
    assert not any(line.startswith(("create ", "update ", "dep add ", "dep remove ")) for line in trace.read_text().splitlines())


def test_revision_receipt_preserves_fields_and_external_edges() -> None:
    receipt = json.loads((GRAPH_FIXTURE_ROOT / "receipt-graph-pour.json").read_text(encoding="utf-8"))
    changes = [
        {"change": "field_change", "bead": "proj-1", "status": "closed", "field": "title", "before": "Old", "after": "New"},
        {"change": "retain_external_edge", "from": "outside-1", "to": "proj-1", "kind": "blocks"},
        {"change": "retain_external_edge", "from": "proj-1", "to": "outside-2", "kind": "blocks"},
    ]
    receipt["graph"]["changes"] = changes
    decoded = beads.BeadComposeReceipt.from_json(json.dumps(receipt))
    assert decoded.graph["changes"] == changes
    assert decoded.to_json()["graph"]["changes"] == changes
    assert decoded.schema == beads.BEADS_SCHEMA_V1


def test_revision_blocked_graph_path_has_a_typed_diagnostic(tmp_path: Path) -> None:
    template = tmp_path / "sample.formula.toml.j2"
    template.write_text('formula = "sample"\n', encoding="utf-8")
    (tmp_path / "sample.formula.toml.graph.json").mkdir()
    request = beads.BeadComposeRequest.create(
        tmp_path, template, tmp_path / "sample.formula.toml", {},
        formula_name="sample", bd_executable=tmp_path / "must-not-run",
        parent="proj-1", pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )
    refused = beads.preview_repour(request)
    assert type(refused) is beads.ScError
    assert refused.code == "BEADS_OUTPUT_PATH_INVALID"
    assert refused.details["field"] == "graph_plan"


def test_revision_execution_reports_exact_graph_changes(tmp_path: Path) -> None:
    executable, _config, _trace = _write_revision_bd(tmp_path, scenario="graph")
    template = tmp_path / "sample.formula.toml.j2"
    template.write_text('formula = "sample"\n', encoding="utf-8")
    request = beads.BeadComposeRequest.create(
        tmp_path, template, tmp_path / "sample.formula.toml", {},
        formula_name="sample", bd_executable=executable, parent="proj-1",
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )
    changes = beads.preview_repour(request, allow_uncommitted=True).graph["changes"]
    assert {"change": "add_node", "step": "build"} in changes
    assert {"change": "add_node", "step": "verify"} in changes
    assert {"change": "add_edge", "from": "step:verify", "to": "step:build", "kind": "blocks"} in changes
    assert {"change": "remove_internal_edge", "from": "proj-3", "to": "proj-1", "kind": "blocks"} in changes
    assert {"change": "retain_external_edge", "from": "outside-1", "to": "proj-3", "kind": "blocks"} in changes
    assert {"change": "retain_external_edge", "from": "proj-3", "to": "outside-2", "kind": "blocks"} in changes
    assert {"change": "mark_removed_node", "bead": "proj-3", "status": "closed", "remove_command": "bd delete -- 'proj-3'"} in changes


def test_revision_refusal_is_exposed_on_receipt_and_json(tmp_path: Path) -> None:
    executable, config, _trace = _write_revision_bd(tmp_path, scenario="graph")
    settings = json.loads(config.read_text(encoding="utf-8"))
    settings["bad_step"] = True
    config.write_text(json.dumps(settings), encoding="utf-8")
    template = tmp_path / "sample.formula.toml.j2"
    template.write_text('formula = "sample"\n', encoding="utf-8")
    request = beads.BeadComposeRequest.create(
        tmp_path, template, tmp_path / "sample.formula.toml", {},
        operation="repour", formula_name="sample", bd_executable=executable,
        parent="proj-1",
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )

    receipt = beads.preview_repour(request, allow_uncommitted=True)

    assert receipt.outcome.kind == "refused"
    assert receipt.error["code"] == "BEADS_GRAPH_ID_INVALID"
    assert receipt.error["details"]["rule"]
    assert receipt.to_json()["error"] == receipt.error


def test_pour_and_repour_expose_the_documented_revision_controls() -> None:
    pour_parameters = inspect.signature(beads.pour).parameters
    repour_parameters = inspect.signature(beads.repour).parameters
    assert "root" in pour_parameters and "dry_run" in pour_parameters
    assert "allow_uncommitted" not in pour_parameters
    direct_parameters = inspect.signature(beads.pour_formula).parameters
    assert {"render_by", "strict", "allow_uncommitted"} <= direct_parameters.keys()
    assert direct_parameters["render_by"].default is None
    assert "root" in repour_parameters and "dry_run" in repour_parameters
    assert "allow_uncommitted" in repour_parameters

@pytest.mark.skipif(os.name == "nt", reason="controlled POSIX executable")
def test_pour_formula_propagates_registry_discovery_failure(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    executable = tmp_path / "bd"
    executable.write_text("#!/bin/sh\nprintf '%s' registry-sentinel >&2\nexit 7\n", encoding="utf-8")
    executable.chmod(0o755)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("PATH", str(tmp_path))
    raised = beads.pour_formula("missing", dry_run=True)
    assert type(raised) is beads.ScError
    assert raised.code == "BEADS_WHERE_FAILED"


def test_missing_working_directory_uses_template_path_error(tmp_path: Path) -> None:
    missing = tmp_path / "missing-workspace"
    request = beads.BeadComposeRequest.create(
        missing, "sample.formula.toml.j2", "sample.formula.toml", {},
    )
    caught = beads.render(request)
    assert type(caught) is beads.ScError
    assert caught.code == "BEADS_TEMPLATE_PATH_INVALID"
    assert str(missing) in caught.message


@pytest.mark.parametrize("value", [None, 1, b"{}", {}, "\ud800"], ids=["none", "integer", "bytes", "dict", "surrogate"])
def test_receipt_from_json_bad_argument_returns_coded_error(value: object) -> None:
    result = beads.BeadComposeReceipt.from_json(value)
    _assert_argument(result, "receipt_json", "a str", type(value).__name__)
    assert result.cause
    assert result.hints == ["Pass `receipt_json` as a str."]


@pytest.mark.parametrize("value", [["ab"], [["a", "b"]]], ids=["string-pair", "list-pair"])
def test_bead_variables_refuses_pair_lists_and_keeps_mapping_proxy(
    tmp_path: Path, value: object
) -> None:
    from collections import UserDict
    from types import MappingProxyType

    # Mapping acceptance is already-green safety coverage; list refusal is the regression.
    for mapping in [MappingProxyType({"a": "b"}), UserDict({"a": "b"})]:
        accepted = beads.BeadComposeRequest.create(
            tmp_path, tmp_path / "t.j2", tmp_path / "o.toml", {}, bead_variables=mapping,
        )
        assert type(accepted) is beads.BeadComposeRequest
        assert accepted.bead_variables == {"a": "b"}
    result = beads.BeadComposeRequest.create(
        tmp_path, tmp_path / "t.j2", tmp_path / "o.toml", {}, bead_variables=value,
    )
    _assert_argument(result, "bead_variables", "a mapping of strings to strings", "list")
    assert result.cause
    assert result.hints == ["Pass `bead_variables` as a mapping of strings to strings."]


def test_ten_thousand_level_compose_variable_returns_refusal_without_crashing() -> None:
    script = """\
import json
import sys
import sc_composer_beads as beads
sys.setrecursionlimit(50000)
value = None
for _ in range(10000):
    value = [value]
result = beads.BeadComposeRequest.create('.', '.', '.', {'deep': value})
assert type(result) is beads.ScError, type(result)
assert result.code == 'BEADS_REQUEST_DESERIALIZATION_FAILED', result.to_json()
assert result.details['stage'] == 'request', result.to_json()
print(json.dumps({'code': result.code, 'stage': result.details['stage']}))
"""
    completed = _run_cli_with_failure_output(
        [sys.executable, "-c", script], purpose="deep compose variable child",
        cwd=REPOSITORY_ROOT, capture_output=True, text=True, check=False,
        timeout=PINNED_FIXTURE_HANG_GUARD_SECONDS,
    )
    assert completed.returncode == 0, (
        f"deep input child exited {completed.returncode}; "
        f"stdout={completed.stdout!r}; stderr={completed.stderr!r}"
    )
    assert json.loads(completed.stdout) == {
        "code": "BEADS_REQUEST_DESERIALIZATION_FAILED", "stage": "request",
    }


@pytest.mark.parametrize("field", ["compose_variables", "relations"])
def test_json_dumps_recursion_error_is_a_request_error_in_child(field: str) -> None:
    script = f"""\
import json
import sc_composer_beads as beads
field = {field!r}
real_dumps = json.dumps
calls = 0
def fail_dumps(*args, **kwargs):
    global calls
    calls += 1
    if field == 'compose_variables' or calls == 2:
        raise RecursionError('controlled serialization recursion failure')
    return real_dumps(*args, **kwargs)
json.dumps = fail_dumps
kwargs = {{'relations': [{{'from': 'step:child', 'to': 'bead:dependency', 'type': 'blocks'}}]}} if field == 'relations' else {{}}
result = beads.BeadComposeRequest.create('.', '.', '.', {{}}, **kwargs)
assert type(result) is beads.ScError, result
assert result.code == 'BEADS_REQUEST_DESERIALIZATION_FAILED', result.to_json()
assert result.details['stage'] == 'request', result.to_json()
assert field in result.message, result.to_json()
print(field)
"""
    completed = _run_cli_with_failure_output(
        [sys.executable, "-c", script], purpose=f"forced {field} recursion child",
        cwd=REPOSITORY_ROOT, capture_output=True, text=True, check=False,
        timeout=PINNED_FIXTURE_HANG_GUARD_SECONDS,
    )
    assert completed.returncode == 0, (
        f"{field} recursion child exited {completed.returncode}; "
        f"stdout={completed.stdout!r}; stderr={completed.stderr!r}"
    )
    assert completed.stdout.strip() == field


def test_compose_variable_integer_outside_json_range_is_refused(tmp_path: Path) -> None:
    result = beads.BeadComposeRequest.create(
        tmp_path, tmp_path / "t.j2", tmp_path / "o.toml",
        {"value": 1180591620717411303424},
    )
    assert type(result) is beads.ScError
    assert result.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert result.details["stage"] == "request"
    assert "1180591620717411303424" in result.message
    assert result.hints


def test_relation_sidecar_expansion_is_opt_in(tmp_path: Path) -> None:
    executable, _config, _trace = _write_revision_bd(tmp_path, scenario="graph")
    template = tmp_path / "sample.formula.toml.j2"
    template.write_text('formula = "sample"\n', encoding="utf-8")
    (tmp_path / "sample.relations.json").write_text(
        json.dumps({"relations": [{"from": "step:build", "to": "step:{each}", "type": "related", "each": "targets"}]}),
        encoding="utf-8",
    )
    args = (tmp_path, template, tmp_path / "sample.formula.toml", {"targets": ["verify"]})
    kwargs = {"operation": "preview_attach", "parent": "proj-1", "ref": "chain", "bd_executable": executable}
    default = beads.BeadComposeRequest.create(*args, **kwargs)
    enabled = beads.BeadComposeRequest.create(*args, **kwargs, expand_relation_rules=True)
    assert default.expand_relation_rules is False
    assert enabled.expand_relation_rules is True
    error = beads.BeadComposeRequest.create(*args, **kwargs, expand_relation_rules="true")
    assert isinstance(error, beads.ScError)
    assert error.code == "ERR_ARGUMENT" and error.details["argument"]["name"] == "expand_relation_rules"
    default_result = beads.preview_attach(default)
    enabled_result = beads.preview_attach(enabled)
    assert not isinstance(default_result, beads.ScError), default_result
    assert not isinstance(enabled_result, beads.ScError), enabled_result
    default_json = default_result.to_json()
    enabled_json = enabled_result.to_json()
    assert default_json["outcome"] == "succeeded", default_json
    assert enabled_json["outcome"] == "succeeded", enabled_json
    def related(result):
        return [edge for edge in result["graph"]["edges"] if edge["type"] == "related"]
    assert related(default_json) == []
    assert [(edge["from"], edge["to"]) for edge in related(enabled_json)] == [
        ("proj-1.chain-build", "proj-1.chain-verify")
    ]


def test_relation_rule_flag_type_corpus(tmp_path: Path) -> None:
    import random
    import string

    rng = random.Random(2112)
    candidates = [None, [], {}, 1.5] + [
        "".join(rng.choices(string.ascii_letters, k=length)) for length in range(48)
    ]
    for value in candidates:
        result = beads.BeadComposeRequest.create(
            tmp_path, tmp_path / "sample.formula.toml.j2", tmp_path / "sample.formula.toml", {},
            expand_relation_rules=value,
        )
        assert isinstance(result, beads.ScError), repr(value)
        assert result.code == "ERR_ARGUMENT"
        assert result.details["argument"]["name"] == "expand_relation_rules"
