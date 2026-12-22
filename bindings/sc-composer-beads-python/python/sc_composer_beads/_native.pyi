from os import PathLike
from typing import Any, Mapping

BEADS_SCHEMA_V1: str
BEADS_GRAPH_DIRTY: str
BEADS_GRAPH_DIRTY_UNKNOWN: str
BEADS_GRAPH_APPLY_PARTIAL: str
BEADS_GRAPH_PARENT_NOT_FOUND: str
BEADS_GRAPH_ID_INVALID: str
BEADS_GRAPH_SCOPE_MISMATCH: str
BEADS_GRAPH_FORMULA_UNSUPPORTED: str
BEADS_GRAPH_RELATION_INVALID: str
BEADS_GRAPH_CONFLICT: str
BEADS_GRAPH_EDGE_CONFLICT: str
BEADS_GRAPH_EDGE_MISSING: str
BEADS_GRAPH_READ_FAILED: str
BEADS_GRAPH_APPLY_FAILED: str
BEADS_GRAPH_APPLY_UNCONFIRMED: str


class ScError:
    code: str
    class_name: str
    severity: str
    message: str
    details: dict[str, Any]
    hints: list[str]
    cause: list[dict[str, Any]]
    def to_json(self) -> str: ...


class EffectiveRoots:
    roots: list[dict[str, str]]
    warnings: list[dict[str, str]]


class BeadOperation:
    RENDER: str
    VALIDATE: str
    PREVIEW_POUR: str
    POUR: str
    PREVIEW_ATTACH: str
    ATTACH: str
    REPOUR: str
    PREVIEW_REPOUR: str


class PourAuthorization:
    CREATE_PERSISTENT_BEADS: str


class BeadStage:
    REQUEST: str
    RECEIPT: str
    OUTPUT: str
    RENDER: str
    VALIDATE: str
    RESOLVE_ACTIVE_REGISTRY: str
    PREVIEW_POUR: str
    POUR: str
    PREVIEW_ATTACH: str
    ATTACH: str
    REPOUR: str


class BeadStageOutcome:
    kind: str
    code: str | None


class BeadOutcome:
    kind: str
    code: str | None


class BeadStageReceipt:
    stage: str
    argv: list[str]
    exit_status: int | None
    elapsed_ms: int
    stdout_excerpt: str
    stderr_excerpt: str
    outcome: BeadStageOutcome


class BeadComposeReceipt:
    @classmethod
    def from_json(cls, receipt_json: str) -> BeadComposeReceipt | ScError: ...

    def to_json(self) -> Any: ...

    schema: str
    operation: str
    rendered_formula: str
    stages: list[BeadStageReceipt]
    outcome: BeadOutcome
    pour_mode: str | None
    graph: Any | None
    missing_edges: list[dict[str, str]]
    error: dict[str, Any] | None
    ephemeral_paths: list[str]


class BeadComposeRequest:
    @staticmethod
    def create(
        working_directory: str | PathLike[str],
        template: str | PathLike[str],
        rendered_formula: str | PathLike[str],
        compose_variables: dict[str, Any],
        *,
        operation: str = "render",
        formula_name: str | None = None,
        bead_variables: Mapping[str, str] | None = None,
        bd_executable: str | PathLike[str] | None = None,
        pour_authorization: str | None = None,
        parent: str | None = None,
        ref: str | None = None,
        relations: list[Mapping[str, str]] | None = None,
        expand_relation_rules: bool = False,
        schema: str = BEADS_SCHEMA_V1,
    ) -> BeadComposeRequest | ScError: ...

    schema: str
    operation: str
    working_directory: str
    template: str
    rendered_formula: str
    compose_variables: Mapping[str, Any]
    formula_name: str | None
    bead_variables: Mapping[str, str]
    bd_executable: str | None
    pour_authorization: str | None
    parent: str | None
    ref: str | None
    relations: list[dict[str, str]]
    @property
    def expand_relation_rules(self) -> bool: ...


def execute(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False) -> BeadComposeReceipt | ScError: ...
def load_allowed_roots(start: str | PathLike[str]) -> EffectiveRoots | ScError: ...
def render(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False) -> BeadComposeReceipt | ScError: ...
def validate(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False) -> BeadComposeReceipt | ScError: ...
def preview_pour(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False, root: str | None = None) -> BeadComposeReceipt | ScError: ...
def pour(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False, root: str | None = None, dry_run: bool = False) -> BeadComposeReceipt | ScError: ...
def pour_formula(formula: str | PathLike[str], *, variables: Mapping[str, str] | None = None, root: str | PathLike[str] | None = None, dry_run: bool = False, render_by: str | None = None, strict: bool = False, allow_uncommitted: bool = False) -> BeadComposeReceipt | ScError: ...
def preview_attach(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False) -> BeadComposeReceipt | ScError: ...
def attach(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False) -> BeadComposeReceipt | ScError: ...

def repour(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False, root: str | None = None, dry_run: bool = False, allow_uncommitted: bool = False) -> BeadComposeReceipt | ScError: ...

def preview_repour(request: BeadComposeRequest, *, render_by: str = "sc-compose", strict: bool = False, root: str | None = None, allow_uncommitted: bool = False) -> BeadComposeReceipt | ScError: ...
