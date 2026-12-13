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
FIXTURE_ROOT = REPOSITORY_ROOT / "crates/sc-composer-beads/tests/fixtures/beads"
GRAPH_FIXTURE_ROOT = FIXTURE_ROOT / "graph"
BD_INIT_HANG_GUARD_SECONDS = 5 * 60
PINNED_BEADS_PREVIEW_TIMEOUT_SECONDS = 10 * 60
PINNED_BEADS_PREVIEW_CHILD_ENV = "SC_COMPOSER_BEADS_PINNED_PREVIEW_CHILD"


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


def _isolate_bd_environment(directory: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Keep Beads state and configuration inside this test's temporary directory."""
    home = directory / ".home"
    (home / ".config").mkdir(parents=True, exist_ok=True)
    for name in tuple(os.environ):
        if name.startswith(("BEADS_", "BD_DOLT_")):
            monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(home / ".config"))
    monkeypatch.setenv("BEADS_DIR", str(directory / ".beads"))
    monkeypatch.setenv("BEADS_NO_DAEMON", "1")
    monkeypatch.setenv("BD_DOLT_AUTO_PUSH", "false")
    monkeypatch.setenv("BD_DOLT_LOCAL_ONLY", "true")


def test_pytest_user_and_beads_environment_is_isolated(tmp_path: Path) -> None:
    for name in (
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
        "BEADS_DIR",
    ):
        assert Path(os.environ[name]).is_relative_to(tmp_path)
    assert os.environ["BEADS_NO_DAEMON"] == "1"
    assert os.environ["BD_DOLT_AUTO_PUSH"] == "false"
    assert os.environ["BD_DOLT_LOCAL_ONLY"] == "true"
    assert "BD_DOLT_DATABASE" not in os.environ


@pytest.mark.parametrize(
    ("class_name", "enum_type"),
    [("BeadOperation", beads.BeadOperation), ("BeadStage", beads.BeadStage)],
)
def test_enum_class_attributes_match_handwritten_stub(class_name: str, enum_type: type) -> None:
    stub = (
        REPOSITORY_ROOT
        / "bindings/sc-composer-beads-python/python/sc_composer_beads/_native.pyi"
    ).read_text(encoding="utf-8")
    declaration = f"class {class_name}:\n"
    block = stub.split(declaration, maxsplit=1)[1].split("\n\n", maxsplit=1)[0]
    stub_names = {
        line.strip().split(":", maxsplit=1)[0]
        for line in block.splitlines()
        if line.startswith("    ") and ": str" in line
    }
    runtime_names = {name for name in dir(enum_type) if name.isupper()}

    assert runtime_names == stub_names
    assert {getattr(enum_type, name) for name in runtime_names} == {
        name.lower() for name in stub_names
    }


def test_bd_init_timeout_reports_captured_output(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    def stalled_init(command, **options):
        assert options["timeout"] == BD_INIT_HANG_GUARD_SECONDS
        raise subprocess.TimeoutExpired(command, options["timeout"], output=b"waiting", stderr=b"locked")

    monkeypatch.setattr(subprocess, "run", stalled_init)
    with pytest.raises(pytest.fail.Exception) as failure:
        _init_bd(Path("bd"), tmp_path)
    assert "failure-only hang guard" in str(failure.value)
    assert "waiting" in str(failure.value) and "locked" in str(failure.value)


def _resolve_sc_compose_cli() -> Path:
    """Resolve the prebuilt CLI supplied by the test environment."""
    supplied = os.environ.get("SC_COMPOSE_TEST_CLI")
    if not supplied:
        pytest.skip("SC_COMPOSE_TEST_CLI is not set")
    executable = Path(supplied).resolve()
    if not executable.is_file():
        pytest.fail(f"SC_COMPOSE_TEST_CLI is not a prebuilt executable: {executable}")
    return executable


@pytest.fixture(scope="session")
def sc_compose_cli() -> Path:
    return _resolve_sc_compose_cli()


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
    return beads.BeadComposeRequest(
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


def test_bead_exception_constructor_preserves_native_contract() -> None:
    error = beads.BeadComposeError("CODE", "message", "render", {"b": "2", "a": "1"})
    assert isinstance(error, Exception)
    assert error.args == ("CODE", "message", "render", {"b": "2", "a": "1"})
    assert str(error) == "message"
    assert (error.code, error.message, error.stage, error.details) == (
        "CODE", "message", "render", {"a": "1", "b": "2"}
    )
    assert str(inspect.signature(beads.BeadComposeError)) == "(code, message, stage=None, details=None)"
    for attribute in ("code", "message", "stage", "details"):
        with pytest.raises(AttributeError):
            setattr(error, attribute, "changed")
    with pytest.raises(TypeError):
        beads.BeadComposeError(code="CODE", message="message")
    with pytest.raises(TypeError):
        beads.BeadComposeError("CODE", "message", None, {"bad": 1})
    for details in ([("a", "1")], (("a", "1"),)):
        with pytest.raises(TypeError):
            beads.BeadComposeError("CODE", "message", None, details)
    supplied = {"a": "1"}
    copied = beads.BeadComposeError("CODE", "message", None, supplied)
    supplied["a"] = "changed"
    assert copied.details == {"a": "1"}
    result = copied.details
    result["a"] = "local"
    assert copied.details == {"a": "1"}
    with pytest.raises(TypeError):
        type("Derived", (beads.BeadComposeError,), {})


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
    request = beads.BeadComposeRequest(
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

    empty_request = beads.BeadComposeRequest(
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
    request = beads.BeadComposeRequest(
        tmp_path,
        tmp_path / "template.formula.toml.j2",
        tmp_path / "output.formula.toml",
        {},
        bd_executable=executable,
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )

    assert request.pour_authorization == beads.PourAuthorization.CREATE_PERSISTENT_BEADS


def test_receipt_decode_errors_have_a_receipt_code_and_stage() -> None:
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeReceipt.from_json("{}")

    assert raised.value.code == "BEADS_RECEIPT_DESERIALIZATION_FAILED"
    assert raised.value.stage == "receipt"
    assert raised.value.message.startswith("failed to decode receipt:")


@pytest.mark.parametrize("name", ["render", "validate", "preview_pour", "pour", "preview_attach", "attach"])
def test_operation_names_preserve_the_wire_contract(tmp_path: Path, name: str) -> None:
    request = beads.BeadComposeRequest(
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
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path, tmp_path / "template.j2", tmp_path / "output.toml", {}, operation=name
        )

    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"
    assert raised.value.message == (
        f"operation: unknown variant `{name}`, expected one of `render`, `validate`, "
        "`preview_pour`, `pour`, `preview_attach`, `attach`, `repour`, `preview_repour`"
    )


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

    receipt = beads.BeadComposeReceipt.from_json(wire)

    with pytest.raises(beads.BeadComposeError) as raised:
        _ = receipt.graph

    assert raised.value.code == "BEADS_OUTPUT_SERIALIZATION_FAILED"
    assert raised.value.stage == "output"
    assert message in raised.value.message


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
    try:
        completed = subprocess.run(
            [
                str(sc_compose_cli),
                "bead",
                "preview-pour",
                "--request",
                str(request_path),
                "--json",
            ],
            cwd=REPOSITORY_ROOT,
            check=True,
            capture_output=True,
            text=True,
            timeout=120,
        )
    except subprocess.TimeoutExpired as exc:
        pytest.fail(f"prebuilt CLI did not finish; stdout={exc.stdout!r}; stderr={exc.stderr!r}")
    cli_receipt = json.loads(completed.stdout)["payload"]
    assert cli_receipt["operation"] == python_receipt.operation
    assert [stage["stage"] for stage in cli_receipt["stages"]] == [
        stage.stage for stage in python_receipt.stages
    ]
    assert cli_receipt["outcome"] == python_receipt.outcome.kind


def test_pour_refuses_before_starting_the_runner(tmp_path: Path) -> None:
    executable, trace = _write_fake_bd(tmp_path)

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.pour(_request(tmp_path, executable, operation="pour"))

    assert raised.value.code == "BEADS_POUR_AUTH_REQUIRED"
    assert not trace.exists()


def test_execute_preserves_the_request_operation(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    receipt = beads.execute(_request(tmp_path, executable, operation="preview_pour"))

    assert receipt.operation == "preview_pour"
    assert receipt.stages[-1].stage == "preview_pour"


@pytest.mark.parametrize(
    ("bead_variables", "message"),
    [
        ("not a mapping", "bead_variables: TypeError: 'str' object is not an instance of 'dict'"),
        ({1: "value"}, "bead_variables: TypeError: 'int' object is not an instance of 'str'"),
        ({"name": 1}, "bead_variables: TypeError: 'int' object is not an instance of 'str'"),
    ],
)
def test_bead_variables_use_pyo3_extraction_errors(
    tmp_path: Path, bead_variables: object, message: str
) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {},
            bead_variables=bead_variables,
            bd_executable=executable,
        )

    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"
    assert raised.value.message == message


def test_compose_variables_reject_unsupported_python_values(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {"unsupported": {1, 2, 3}},
            bd_executable=executable,
        )

    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"


def test_compose_variables_reject_non_string_object_keys(tmp_path: Path) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {"nested": {1: "value"}},
            bd_executable=executable,
        )

    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"
    assert raised.value.message == "compose_variables object keys must be strings"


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
    request = beads.BeadComposeRequest(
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
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {},
            operation="preview_attach",
            parent=parent,
            ref=reference,
        )

    assert raised.value.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.value.stage == "validate"
    assert raised.value.recovery == "Correct the identifier according to the named field's grammar."
    if parent != "proj-100":
        assert raised.value.details == {"field": "bead", "value": parent, "rule": "bead ids are non-empty and contain no whitespace or control characters"}
        assert "bead ids are non-empty and contain no whitespace or control characters" in str(raised.value)
    else:
        assert raised.value.details == {"field": "ref", "value": reference, "rule": "ref is [A-Za-z0-9_-]{1,32}"}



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

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {},
            relations=[relation],
            bd_executable=executable,
        )

    assert raised.value.code == expected_code
    assert raised.value.stage == "request"


@pytest.mark.parametrize("value", [float("nan"), float("inf"), -float("inf")])
def test_compose_variables_reject_non_finite_floats(tmp_path: Path, value: float) -> None:
    executable, _trace = _write_fake_bd(tmp_path)

    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.toml.j2",
            tmp_path / "output.toml",
            {"value": value},
            bd_executable=executable,
        )

    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"
    assert raised.value.message == "compose_variables floating-point values must be finite"


@pytest.mark.parametrize("container_kind", ["dict", "list"])
def test_compose_variables_subclass_depth_is_bounded_in_child(
    tmp_path: Path, container_kind: str
) -> None:
    script = r"""
import sys
from pathlib import Path

sys.setrecursionlimit(10_000)

import sc_composer_beads as beads

directory = Path(sys.argv[1])
container_kind = sys.argv[2]
nested = None
if container_kind == "dict":
    nested = {}
    for _ in range(5_000):
        nested = {"nested": nested}

    class NestedDict(dict):
        pass

    variables = NestedDict(nested)
else:
    nested = []
    for _ in range(5_000):
        nested = [nested]

    class NestedList(list):
        def __iter__(self):
            return iter((self.serialized_value,))

    variables = {"nested": NestedList()}
    variables["nested"].serialized_value = nested

try:
    beads.BeadComposeRequest(
        directory,
        directory / "template.toml.j2",
        directory / "output.toml",
        variables,
    )
except beads.BeadComposeError as error:
    assert error.code == "BEADS_REQUEST_DESERIALIZATION_FAILED", error
    assert error.stage == "request", error
    assert error.message == "compose_variables exceeds maximum nesting depth of 128", error
else:
    raise AssertionError("deep subclass input unexpectedly constructed")
"""
    try:
        completed = subprocess.run(
            [sys.executable, "-c", script, str(tmp_path), container_kind],
            cwd=REPOSITORY_ROOT,
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
    except subprocess.TimeoutExpired as exc:
        pytest.fail(
            "subclass depth guard hit the 60s failure-only hang guard; "
            f"stdout={exc.stdout!r}; stderr={exc.stderr!r}"
        )

    assert completed.returncode == 0, (
        f"{container_kind} subclass child exited {completed.returncode}; "
        f"stdout={completed.stdout!r}; stderr={completed.stderr!r}"
    )


@pytest.mark.skipif(
    "BD_EXECUTABLE" not in os.environ,
    reason="the pinned Beads executable is configured by the CI wheel job",
)
def test_installed_wheel_runs_the_pinned_beads_fixture(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Exercise the installed wheel with the same canonical fixture as R.1/R.2."""
    if os.environ.get(PINNED_BEADS_PREVIEW_CHILD_ENV) != "1":
        child_environment = os.environ.copy()
        child_environment[PINNED_BEADS_PREVIEW_CHILD_ENV] = "1"
        try:
            completed = subprocess.run(
                [
                    sys.executable,
                    "-m",
                    "pytest",
                    "-q",
                    f"{Path(__file__).resolve()}::test_installed_wheel_runs_the_pinned_beads_fixture",
                ],
                cwd=REPOSITORY_ROOT,
                env=child_environment,
                capture_output=True,
                text=True,
                timeout=PINNED_BEADS_PREVIEW_TIMEOUT_SECONDS,
                check=False,
            )
        except subprocess.TimeoutExpired as exc:
            pytest.fail(
                f"pinned Beads preview hit the {PINNED_BEADS_PREVIEW_TIMEOUT_SECONDS}s "
                f"failure-only hang guard; stdout={exc.stdout!r}; stderr={exc.stderr!r}"
            )
        assert completed.returncode == 0, (
            f"pinned Beads preview child failed with exit {completed.returncode}; "
            f"stdout={completed.stdout!r}; stderr={completed.stderr!r}"
        )
        return

    executable = Path(os.environ["BD_EXECUTABLE"])
    monkeypatch.setenv("BEADS_DIR", str(tmp_path.parent / "shared-beads"))
    monkeypatch.setenv("BD_DOLT_DATABASE", "shared-store")
    _isolate_bd_environment(tmp_path, monkeypatch)

    assert os.environ["BEADS_DIR"] == str(tmp_path / ".beads")
    assert "BD_DOLT_DATABASE" not in os.environ
    assert os.environ["HOME"] == str(tmp_path / ".home")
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
    with pytest.raises(beads.BeadComposeError) as caught:
        beads.BeadComposeRequest(
            tmp_path,
            tmp_path / "template.formula.toml.j2",
            output,
            {},
            operation="pour",
            formula_name="workflow",
            pour_authorization="invalid",
        )
    assert caught.value.code == "BEADS_POUR_AUTH_INVALID"
    assert caught.value.stage == "request"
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
    request = beads.BeadComposeRequest(
        tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {},
        operation=operation, formula_name=name,
    )
    assert request.formula_name == name


@pytest.mark.parametrize("operation", ["render", "validate", "preview_pour", "pour"])
def test_constructor_treats_empty_formula_name_as_absent_for_non_attach(tmp_path, operation) -> None:
    request = beads.BeadComposeRequest(
        tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {},
        operation=operation, formula_name="",
    )
    assert request.formula_name is None


@pytest.mark.parametrize("operation", ["attach", "preview_attach"])
@pytest.mark.parametrize("name", ["café", "a+b", ""])
def test_constructor_requires_portable_formula_name_for_attach(tmp_path, operation, name) -> None:
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(
            tmp_path, tmp_path / "f.formula.toml.j2", tmp_path / "f.formula.toml", {},
            operation=operation, parent="proj-1", ref="valid", formula_name=name,
        )
    assert raised.value.code == "BEADS_GRAPH_ID_INVALID"
    assert raised.value.details["field"] == "formula"
    assert raised.value.details["value"] == name
    assert raised.value.details["rule"]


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
    unauthorized = beads.BeadComposeRequest(
        tmp_path, template, destination, {}, operation="attach", parent="proj-1", ref="release",
        bd_executable=executable,
    )
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.attach(unauthorized)
    assert raised.value.code == "BEADS_POUR_AUTH_REQUIRED"
    assert not destination.exists() and not trace.exists()

    duplicate = beads.BeadComposeRequest(
        tmp_path, template, destination, {"name": "first"}, operation="preview_attach",
        parent="proj-1", ref="release", bead_variables={"name": "second"}, bd_executable=executable,
    )
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.preview_attach(duplicate)
    assert raised.value.code == "BEADS_VARIABLE_KEY_DUPLICATE"
    assert not destination.exists() and not trace.exists()


def test_python_strict_is_explicit_and_schema_scoped(tmp_path: Path) -> None:
    template = tmp_path / "strict.formula.toml.j2"
    destination = tmp_path / "strict.formula.toml"
    template.write_text('---\nrequired_variables: []\n---\ntitle = "{{ value }}"\n', encoding="utf-8")
    request = beads.BeadComposeRequest(tmp_path, template, destination, {"value": "allowed"}, operation="render")
    assert beads.render(request).outcome.kind == "succeeded"
    assert beads.render(request, strict=True).outcome.kind == "failed"
    template.write_text('title = "{{ value }}"\n', encoding="utf-8")
    assert beads.render(request, strict=True).outcome.kind == "succeeded"


def test_repour_wire_values_and_additive_actions(tmp_path: Path) -> None:
    assert beads.BeadOperation.REPOUR == beads.BeadStage.REPOUR == "repour"
    request = beads.BeadComposeRequest(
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
    request = beads.BeadComposeRequest(
        tmp_path, template, tmp_path / "sample.formula.toml", {},
        formula_name="sample", bd_executable=executable, parent="proj-1",
        pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )
    with pytest.raises(beads.BeadComposeError) as conflict:
        beads.preview_pour(request)
    assert conflict.value.code == beads.BEADS_GRAPH_CONFLICT
    assert conflict.value.details["reason"] == "plan_changed"
    assert "repour" in conflict.value.recovery
    with pytest.raises(beads.BeadComposeError) as refused:
        beads.repour(request, dry_run=True)
    assert refused.value.code == beads.BEADS_GRAPH_DIRTY_UNKNOWN
    assert refused.value.details["reason"] == "unknown"
    assert "--allow-uncommitted" in refused.value.recovery
    receipt = beads.preview_repour(request, allow_uncommitted=True)
    assert receipt.operation == "preview_repour"
    assert {"change": "add_node", "step": "build"} in receipt.graph["changes"]
    field = {"change": "field_change", "bead": "proj-1", "status": "open", "field": "title", "before": "old", "after": "sample"}
    assert field in receipt.graph["changes"]
    assert receipt.to_json()["graph"]["changes"] == receipt.graph["changes"]
    with pytest.raises(beads.BeadComposeError) as partial:
        beads.repour(request, allow_uncommitted=True)
    assert partial.value.code == beads.BEADS_GRAPH_APPLY_PARTIAL
    assert {"change": "add_node", "step": "build"} in partial.value.details["applied"]
    assert field in partial.value.details["pending"]
    detached = partial.value.details
    detached["applied"].clear()
    assert partial.value.details["applied"]
    assert "pending" in partial.value.details
    assert "rerun" in partial.value.recovery
    # Known-dirty apply refuses without writing; an explicit override reaches apply.
    trace.unlink()
    settings = json.loads(config.read_text(encoding="utf-8"))
    settings["sql"] = "dirty"
    config.write_text(json.dumps(settings), encoding="utf-8")
    with pytest.raises(beads.BeadComposeError) as dirty:
        beads.repour(request)
    assert dirty.value.code == beads.BEADS_GRAPH_DIRTY
    assert "bd dolt commit" in dirty.value.recovery and "--allow-uncommitted" in dirty.value.recovery
    assert not any(line.startswith(("create ", "update ", "dep add ", "dep remove ")) for line in trace.read_text().splitlines())
    with pytest.raises(beads.BeadComposeError) as overridden:
        beads.repour(request, allow_uncommitted=True)
    assert overridden.value.code == beads.BEADS_GRAPH_APPLY_PARTIAL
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
    request = beads.BeadComposeRequest(
        tmp_path, template, tmp_path / "sample.formula.toml", {},
        formula_name="sample", bd_executable=tmp_path / "must-not-run",
        parent="proj-1", pour_authorization=beads.PourAuthorization.CREATE_PERSISTENT_BEADS,
    )
    with pytest.raises(beads.BeadComposeError) as refused:
        beads.preview_repour(request)
    assert refused.value.code == "BEADS_OUTPUT_PATH_INVALID"
    assert refused.value.details["field"] == "graph_plan"


def test_revision_execution_reports_exact_graph_changes(tmp_path: Path) -> None:
    executable, _config, _trace = _write_revision_bd(tmp_path, scenario="graph")
    template = tmp_path / "sample.formula.toml.j2"
    template.write_text('formula = "sample"\n', encoding="utf-8")
    request = beads.BeadComposeRequest(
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


def test_pour_and_repour_expose_the_documented_revision_controls() -> None:
    pour_parameters = inspect.signature(beads.pour).parameters
    repour_parameters = inspect.signature(beads.repour).parameters
    assert "root" in pour_parameters and "dry_run" in pour_parameters
    assert "allow_uncommitted" not in pour_parameters
    assert "root" in repour_parameters and "dry_run" in repour_parameters
    assert "allow_uncommitted" in repour_parameters
