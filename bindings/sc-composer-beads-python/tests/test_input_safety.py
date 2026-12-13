"""Invalid constructor inputs fail without widening roots or killing Python."""

import subprocess
import sys

import pytest
import sc_composer_beads as beads

INPUT_VALIDATION_HANG_GUARD_SECONDS = 5 * 60
CHILD_THREAD_HANG_GUARD_SECONDS = INPUT_VALIDATION_HANG_GUARD_SECONDS - 60


def _run_child(command: list[str]) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            command,
            capture_output=True,
            text=True,
            timeout=INPUT_VALIDATION_HANG_GUARD_SECONDS,
        )
    except subprocess.TimeoutExpired as error:
        pytest.fail(
            f"child process exceeded the {INPUT_VALIDATION_HANG_GUARD_SECONDS}s "
            f"failure-only hang guard; stdout={error.stdout!r}; stderr={error.stderr!r}"
        )


def test_child_timeout_reports_captured_output(monkeypatch):
    def raise_timeout(command, **kwargs):
        raise subprocess.TimeoutExpired(
            command,
            kwargs["timeout"],
            output="partial stdout",
            stderr="partial stderr",
        )

    monkeypatch.setattr(subprocess, "run", raise_timeout)
    with pytest.raises(pytest.fail.Exception) as raised:
        _run_child([sys.executable, "-c", "pass"])
    assert "stdout='partial stdout'" in str(raised.value)
    assert "stderr='partial stderr'" in str(raised.value)


def test_allowed_roots_rejects_a_string(tmp_path):
    with pytest.raises(TypeError):
        beads.BeadComposeRequest(tmp_path, "template", "output", {}, allowed_roots="/srv/x")


@pytest.mark.parametrize("field", ["compose_variables", "relations"])
def test_cyclic_mapping_returns_a_typed_error_in_a_child(tmp_path, field):
    script = """
import sys
import sc_composer_beads as beads
value = {}
value['self'] = value
options = {'compose_variables': {}, 'relations': None}
options[sys.argv[2]] = value
try:
    beads.BeadComposeRequest(sys.argv[1], 'template', 'output', **options)
except beads.BeadComposeError as error:
    assert error.code == 'BEADS_REQUEST_DESERIALIZATION_FAILED'
    assert error.message == sys.argv[2] + ' exceeds maximum nesting depth of 128'
else:
    raise AssertionError('cyclic mapping accepted')
"""
    result = _run_child([sys.executable, "-c", script, str(tmp_path), field, str(CHILD_THREAD_HANG_GUARD_SECONDS)])
    assert result.returncode == 0, result.stderr


def test_invalid_operation_lists_preview_repour(tmp_path):
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(tmp_path, "template", "output", {}, operation="unknown")
    assert "`preview_repour`" in raised.value.message


@pytest.mark.parametrize("field", ["compose_variables", "relations"])
def test_deep_input_returns_a_typed_error_in_a_child(tmp_path, field):
    script = """
import sys
import sc_composer_beads as beads
value = 0
for _ in range(2000):
    value = [value]
options = {'compose_variables': {}, 'relations': None}
options[sys.argv[2]] = {'nested': value}
try:
    beads.BeadComposeRequest(sys.argv[1], 'template', 'output', **options)
except beads.BeadComposeError as error:
    assert error.code == 'BEADS_REQUEST_DESERIALIZATION_FAILED'
    assert error.message == sys.argv[2] + ' exceeds maximum nesting depth of 128'
else:
    raise AssertionError('deep input accepted')
"""
    result = _run_child([sys.executable, "-c", script, str(tmp_path), field, str(CHILD_THREAD_HANG_GUARD_SECONDS)])
    assert result.returncode == 0, result.stderr


def test_relations_non_string_keys_name_the_correct_field(tmp_path):
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(tmp_path, "template", "output", {}, relations=[{1: "bad"}])
    assert raised.value.message == "relations object keys must be strings"


@pytest.mark.parametrize("field", ["compose_variables", "relations"])
def test_fuzz_shape_r1_001_native_depth_bound_with_raised_python_limit(tmp_path, field):
    script = """
import sys
import threading
import sc_composer_beads as beads
sys.setrecursionlimit(20000)
threading.stack_size(2 * 1024 * 1024)
results = []
def run():
    value = []
    for _ in range(5000):
        value = [value]
    options = {'compose_variables': {}, 'relations': None}
    options[sys.argv[2]] = {'v': value}
    try:
        beads.BeadComposeRequest(sys.argv[1], 'template', 'output', **options)
    except beads.BeadComposeError as error:
        results.append((error.code, error.stage, error.message))
thread = threading.Thread(target=run, daemon=True)
thread.start()
thread.join(timeout=float(sys.argv[3]))
if thread.is_alive():
    raise TimeoutError(
        f'depth-validation worker exceeded the '
        f'{sys.argv[3]}s failure-only hang guard; '
        f'partial results={results!r}'
    )
assert results == [('BEADS_REQUEST_DESERIALIZATION_FAILED', 'request',
                    sys.argv[2] + ' exceeds maximum nesting depth of 128')], results
"""
    result = _run_child([sys.executable, "-c", script, str(tmp_path), field, str(CHILD_THREAD_HANG_GUARD_SECONDS)])
    assert result.returncode == 0, result.stderr


@pytest.mark.parametrize("value", [2**64, -(2**63) - 1, 10**30])
def test_fuzz_shape_r1_002_rejects_integers_outside_64_bits(tmp_path, value):
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(tmp_path, "template", "output", {"v": value})
    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"
    assert raised.value.message == "compose_variables integer values must fit in signed or unsigned 64-bit range"


def test_64_bit_integer_boundaries_are_preserved(tmp_path):
    values = {"minimum": -(2**63), "maximum": 2**64 - 1}
    request = beads.BeadComposeRequest(tmp_path, "template", "output", values)
    assert request.compose_variables == values
    assert all(isinstance(value, int) for value in request.compose_variables.values())


def test_fuzz_shape_r2_001_accepts_128_levels_and_rejects_129(tmp_path):
    value = 1
    for _ in range(127):
        value = [value]
    accepted = beads.BeadComposeRequest(tmp_path, "template", "output", {"x": value})
    assert accepted.compose_variables == {"x": value}
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(tmp_path, "template", "output", {"x": [value]})
    assert raised.value.code == "BEADS_REQUEST_DESERIALIZATION_FAILED"
    assert raised.value.stage == "request"
    assert raised.value.message == "compose_variables exceeds maximum nesting depth of 128"
