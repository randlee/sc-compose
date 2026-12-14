"""Typed Python bindings for the versioned sc-composer-beads contract."""

from os import PathLike as _PathLike
from typing import Mapping as _Mapping, Optional as _Optional, Union as _Union

from ._native import *
from ._native import _pour_formula as _pour_formula_native


def pour_formula(
    formula: _Union[str, _PathLike[str]],
    *,
    variables: _Optional[_Mapping[str, str]] = None,
    root: _Optional[_Union[str, _PathLike[str]]] = None,
    dry_run: bool = False,
    render_by: _Optional[str] = None,
    strict: bool = False,
    allow_uncommitted: bool = False,
) -> BeadComposeReceipt:
    """Execute a formula using the direct-pour Beads interface."""
    options = {
        "dry_run": dry_run,
        "strict": strict,
        "allow_uncommitted": allow_uncommitted,
    }
    if render_by is not None:
        options["render_by"] = render_by
    if variables is not None:
        options["variables"] = variables
    if root is not None:
        options["root"] = root
    return _pour_formula_native(formula, options)

__all__ = [
    "BEADS_SCHEMA_V1",
    "BEADS_GRAPH_DIRTY", "BEADS_GRAPH_DIRTY_UNKNOWN", "BEADS_GRAPH_APPLY_PARTIAL",
    "BEADS_GRAPH_APPLY_FAILED", "BEADS_GRAPH_APPLY_UNCONFIRMED", "BEADS_GRAPH_CONFLICT", "BEADS_GRAPH_EDGE_CONFLICT", "BEADS_GRAPH_EDGE_MISSING", "BEADS_GRAPH_FORMULA_UNSUPPORTED", "BEADS_GRAPH_ID_INVALID", "BEADS_GRAPH_PARENT_NOT_FOUND", "BEADS_GRAPH_READ_FAILED", "BEADS_GRAPH_RELATION_INVALID", "BEADS_GRAPH_SCOPE_MISMATCH",
    "BeadComposeError",
    "BeadComposeReceipt",
    "BeadComposeRequest",
    "BeadOperation",
    "BeadOutcome",
    "BeadStage",
    "BeadStageOutcome",
    "BeadStageReceipt",
    "EffectiveRoots",
    "PourAuthorization",
    "execute",
    "load_allowed_roots",
    "pour",
    "attach", "preview_attach", "repour",
    "preview_pour", "preview_repour",
    "pour_formula",
    "render",
    "validate",
]
