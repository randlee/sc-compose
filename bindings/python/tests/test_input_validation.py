"""Invalid input must raise a typed error without terminating the interpreter."""

import itertools
import subprocess
import sys

import pytest
import sc_compose


@pytest.mark.parametrize("setup", ["value = []; value.append(value)", "value = {}; value['self'] = value", "value = 0\nfor _ in range(2000): value = [value]"])
def test_recursive_inputs_return_typed_errors_in_a_child(setup):
    script = "import sc_compose\n" + setup + "\ntry:\n    sc_compose.validate_input_value(value)\nexcept sc_compose.ScValidationError:\n    pass\nelse:\n    raise AssertionError('recursive input was accepted')\n"
    try:
        result = subprocess.run(
            [sys.executable, "-c", script], capture_output=True, text=True, timeout=30
        )
    except subprocess.TimeoutExpired as error:
        pytest.fail(f"recursive input child timed out; stdout={error.stdout!r}, stderr={error.stderr!r}")
    assert result.returncode == 0, result.stderr


@pytest.mark.parametrize("value", [-(2**63) - 1, 2**64, 10**100])
def test_out_of_range_integer_is_rejected(value):
    with pytest.raises(sc_compose.ScValidationError):
        sc_compose.validate_input_value(value)


@pytest.mark.parametrize("value", [b"bytes", {1, 2}, iter([1, 2]), itertools.repeat(1)])
def test_non_json_iterables_are_rejected(value):
    with pytest.raises(sc_compose.ScValidationError):
        sc_compose.validate_input_value(value)


def test_integer_boundaries_and_tuple_values_are_preserved():
    sc_compose.validate_input_value([-(2**63), 2**64 - 1, (True, None, 1.5)])
