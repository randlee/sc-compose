"""Invalid constructor inputs fail without widening roots or killing Python."""

import subprocess
import sys

import pytest
import sc_composer_beads as beads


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
    assert 'Circular reference detected' in error.message
else:
    raise AssertionError('cyclic mapping accepted')
"""
    result = subprocess.run([sys.executable, "-c", script, str(tmp_path), field], capture_output=True, text=True)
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
    assert 'RecursionError' in error.message
else:
    raise AssertionError('deep input accepted')
"""
    result = subprocess.run([sys.executable, "-c", script, str(tmp_path), field], capture_output=True, text=True)
    assert result.returncode == 0, result.stderr


def test_relations_non_string_keys_name_the_correct_field(tmp_path):
    with pytest.raises(beads.BeadComposeError) as raised:
        beads.BeadComposeRequest(tmp_path, "template", "output", {}, relations=[{1: "bad"}])
    assert raised.value.message == "relations object keys must be strings"
