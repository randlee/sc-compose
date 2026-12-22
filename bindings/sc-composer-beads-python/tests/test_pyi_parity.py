"""The stub, native module, and package export the same graph codes."""

import re
from pathlib import Path

import sc_composer_beads as beads
from sc_composer_beads import _native


def test_graph_codes_match_stub_and_public_exports() -> None:
    stub_path = Path(beads.__file__).with_name("_native.pyi")
    stub = set(re.findall(r"^(BEADS_GRAPH_\w+)\s*:", stub_path.read_text(), re.MULTILINE))
    native = {name for name in dir(_native) if name.startswith("BEADS_GRAPH_")}
    exported = {name for name in beads.__all__ if name.startswith("BEADS_GRAPH_")}
    assert stub == native, f"stub-only={stub - native}, native-only={native - stub}"
    assert exported == native, f"export-only={exported - native}, native-only={native - exported}"
