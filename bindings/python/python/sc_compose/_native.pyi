from os import PathLike
from typing import Any, Literal, Mapping, Sequence


class ScError:
    @property
    def code(self) -> str: ...
    @property
    def class_name(self) -> str: ...
    @property
    def severity(self) -> str: ...
    @property
    def message(self) -> str: ...
    @property
    def details(self) -> dict[str, Any]: ...
    @property
    def hints(self) -> list[str]: ...
    @property
    def cause(self) -> list[dict[str, Any]]: ...
    def to_json(self) -> str: ...
    def __str__(self) -> str: ...
    def __repr__(self) -> str: ...


class EffectiveRoots:
    roots: list[dict[str, str]]
    warnings: list[dict[str, str]]


class RuntimeKind:
    CLAUDE: str
    HERMES: str
    CODEX: str
    GEMINI: str
    OPENCODE: str


class ProfileKind:
    AGENT: str
    COMMAND: str
    SKILL: str


class UnknownVariablePolicy:
    ERROR: str
    WARN: str
    IGNORE: str


class JsonEscapeMode:
    AUTO: str
    LEGACY: str


class VariableSource:
    EXPLICIT_INPUT: str
    ENVIRONMENT: str
    BUILTIN: str
    TEMPLATE_INPUT_DEFAULT: str
    FRONTMATTER_DEFAULT: str
    INCLUDED_DEFAULT: str


class DiagnosticSeverity:
    ERROR: str
    WARNING: str
    INFO: str


class DiagnosticCode:
    ERR_INTERNAL: str
    ERR_ARGUMENT: str
    ERR_IO: str
    ERR_USAGE: str
    ERR_RESOLVE_NOT_FOUND: str
    ERR_RESOLVE_ESCAPE: str
    ERR_RESOLVE_AMBIGUOUS: str
    ERR_INCLUDE_ESCAPE: str
    ERR_INCLUDE_NOT_FOUND: str
    ERR_INCLUDE_PERMISSION_DENIED: str
    ERR_INCLUDE_IS_A_DIRECTORY: str
    ERR_INCLUDE_FILESYSTEM_LOOP: str
    ERR_INCLUDE_CYCLE: str
    ERR_INCLUDE_DEPTH: str
    ERR_INCLUDE_DYNAMIC_UNRESOLVED: str
    ERR_VAL_OBJECT_SHAPE: str
    ERR_VAL_DUPLICATE: str
    WARN_VAL_CONFLICTING_DEFAULT_SECTIONS: str
    WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY: str
    WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK: str
    WARN_BEADS_STAGING_CLEANUP: str
    WARN_CONFIG_FILE_UNPARSABLE: str
    WARN_CONFIG_FILE_UNREADABLE: str
    WARN_CONFIG_UNKNOWN_KEY: str
    WARN_CONFIG_ROOT_MISSING: str
    WARN_CONFIG_ROOT_NOT_FOLDER: str
    WARN_CONFIG_INVALID_VALUE: str
    WARN_LINT_REDUNDANT_FILTER_CHAIN: str
    WARN_LINT_CDATA_ESCAPED_VALUE: str
    WARN_LINT_CDATA_UNNEEDED: str
    WARN_RENDER_ESCAPED_MARKUP: str
    WARN_JSON_LEGACY_ESCAPE_MODE: str
    WARN_JSON_QUOTED_PLACEHOLDER: str
    ERR_JSON_MODE_CONTRACT: str
    ERR_JSON_MODE_INCLUDE_CONFLICT: str
    ERR_VAL_EMPTY: str
    ERR_VAL_MISSING_FRONTMATTER: str
    ERR_VAL_MISSING_REQUIRED: str
    ERR_VAL_MISSING_NESTED_FIELD: str
    ERR_VAL_SHAPE_MISMATCH: str
    ERR_VAL_ARRAY_SHAPE_MISMATCH: str
    ERR_VAL_UNDECLARED_TOKEN: str
    ERR_VAL_EXTRA_INPUT: str
    ERR_VAL_UNBOUND_VARIABLE: str
    INFO_VAL_DEFAULT_USED: str
    ERR_RENDER_STDIN_DOUBLE_READ: str
    ERR_RENDER_TEMPLATE: str
    ERR_RENDER_RAISED: str
    ERR_RENDER_WRITE: str
    ERR_RENDER_APPEND_NOT_OBJECT: str
    ERR_RENDER_APPEND_NO_FINAL_NEWLINE: str
    ERR_CONFIG_READONLY: str
    ERR_JSON_ESCAPE_MODE_NON_JSON: str
    ERR_JSON_LEGACY_NON_STRING: str
    ERR_RENDER_JSON_MALFORMED: str
    ERR_RENDER_JSON_DEPTH_LIMIT: str
    ERR_CONFIG_READ: str
    ERR_CONFIG_PARSE: str
    ERR_CONFIG_VARFILE: str
    ERR_CONFIG_PACK_NOT_FOUND: str
    ERR_CONFIG_HELP_TOPIC_NOT_FOUND: str
    ERR_CONFIG_PACK_NOT_RENDERABLE: str
    ERR_CONFIG_TEMPLATE_EXISTS: str
    ERR_EXTRACT_MALFORMED: str
    ERR_EXTRACT_UNSUPPORTED: str
    ERR_EXTRACT_AMBIGUOUS: str
    WARN_EXTRACT_NOT_OBSERVED: str
    WARN_EXTRACT_LOW_CONFIDENCE: str
    WARN_EXTRACT_DIRTY_PREFIX_STRIPPED: str
    ERR_EXTRACT_JSON_MALFORMED: str
    ERR_EXTRACT_JSON_DUPLICATE_KEY: str
    ERR_EXTRACT_JSON_PATH_MISSING: str
    ERR_EXTRACT_JSON_SHAPE_MISMATCH: str
    ERR_EXTRACT_JSON_VALUE_UNSUPPORTED: str
    ERR_EXTRACT_JSON_AMBIGUOUS: str
    ERR_EXTRACT_TEMPLATE_UNSUPPORTED: str
    ERR_EXTRACT_RAW_STATIC_MISMATCH: str
    ERR_EXTRACT_XML_ELEMENT_MISMATCH: str
    ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH: str
    ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH: str
    ERR_EXTRACT_XML_STATIC_MISMATCH: str
    ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED: str
    ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME: str
    ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED: str
    ERR_EXTRACT_FORMAT_UNSUPPORTED: str
    ERR_EXTRACT_YAML_MALFORMED: str
    ERR_EXTRACT_YAML_DUPLICATE_KEY: str
    ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED: str
    ERR_EXTRACT_YAML_DOCUMENT_STREAM: str
    ERR_EXTRACT_YAML_PATH_MISSING: str
    ERR_EXTRACT_YAML_SHAPE_MISMATCH: str
    ERR_EXTRACT_YAML_VALUE_UNSUPPORTED: str
    ERR_EXTRACT_YAML_AMBIGUOUS: str
    ERR_EXTRACT_TOML_MALFORMED: str
    ERR_EXTRACT_INPUT_LIMIT: str
    ERR_EXTRACT_TOML_DUPLICATE_KEY: str
    ERR_EXTRACT_TOML_PATH_MISSING: str
    ERR_EXTRACT_TOML_SHAPE_MISMATCH: str
    ERR_EXTRACT_TOML_VALUE_UNSUPPORTED: str
    ERR_EXTRACT_TOML_AMBIGUOUS: str


class VariableName:
    @staticmethod
    def create(value: str) -> VariableName | ScError: ...
    def __str__(self) -> str: ...


class ProfileName:
    @staticmethod
    def create(value: str) -> ProfileName | ScError: ...
    def __str__(self) -> str: ...


class ConfiningRoot:
    @staticmethod
    def create(path: str | PathLike[str]) -> ConfiningRoot | ScError: ...
    def confine(self, candidate: str | PathLike[str]) -> str | ScError: ...
    def __str__(self) -> str: ...


class ResolverPolicy:
    def __repr__(self) -> str: ...


class ComposeMode:
    @staticmethod
    def file(template_path: str | PathLike[str]) -> ComposeMode | ScError: ...
    @staticmethod
    def profile(kind: str, name: str | ProfileName) -> ComposeMode | ScError: ...
    @property
    def template_path(self) -> str | None: ...
    @property
    def kind(self) -> str | None: ...
    @property
    def name(self) -> str | None: ...


class ComposePolicy:
    @staticmethod
    def create(
        strict_undeclared_variables: bool | None = False,
        unknown_variable_policy: str | None = "ignore",
        unbound_variable_policy: str | None = None,
        max_include_depth: int | None = 32,
        allowed_roots: list[str | PathLike[str] | ConfiningRoot] | None = None,
        passes: list[PassConfig] | None = None,
        json_escape_mode: str | None = None,
    ) -> ComposePolicy | ScError: ...
    @property
    def strict_undeclared_variables(self) -> bool: ...
    @property
    def unknown_variable_policy(self) -> str: ...
    @property
    def unbound_variable_policy(self) -> str | None: ...
    @property
    def max_include_depth(self) -> int: ...
    @property
    def allowed_roots(self) -> list[str]: ...
    @property
    def resolver_policy(self) -> ResolverPolicy: ...
    @property
    def passes(self) -> list[PassConfig]: ...
    @property
    def json_escape_mode(self) -> str | None: ...


class PassConfig:
    @staticmethod
    def create(
        pass_number: int,
        required_variables: list[str | VariableName] | None = None,
        defaults: dict[str, Any] | None = None,
        metadata: dict[str, Any] | None = None,
    ) -> PassConfig | ScError: ...
    @property
    def pass_number(self) -> int: ...
    @property
    def required_variables(self) -> list[VariableName]: ...
    @property
    def defaults(self) -> dict[str, Any]: ...
    @property
    def metadata(self) -> dict[str, Any]: ...


class ComposeRequest:
    @staticmethod
    def create(
        root: str | PathLike[str],
        mode: ComposeMode,
        vars_input: dict[str, Any] | None = None,
        vars_env: dict[str, Any] | None = None,
        vars_defaults: dict[str, Any] | None = None,
        guidance_block: str | None = None,
        user_prompt: str | None = None,
        policy: ComposePolicy | None = None,
        runtime: str | None = None,
    ) -> ComposeRequest | ScError: ...
    @property
    def root(self) -> str: ...
    @property
    def runtime(self) -> str | None: ...
    @property
    def mode(self) -> ComposeMode: ...
    @property
    def policy(self) -> ComposePolicy: ...


class Diagnostic:
    @property
    def severity(self) -> str: ...
    @property
    def code(self) -> str: ...
    @property
    def message(self) -> str: ...
    @property
    def path(self) -> str | None: ...
    @property
    def line(self) -> int | None: ...
    @property
    def column(self) -> int | None: ...
    @property
    def include_chain(self) -> list[str]: ...


class ExtractionDiagnostic:
    @property
    def code(self) -> str: ...
    @property
    def kind(self) -> str: ...
    @property
    def message(self) -> str: ...
    @property
    def occurrence(self) -> int | None: ...


class ExtractionSource:
    @property
    def kind(self) -> str: ...
    @property
    def name(self) -> str | None: ...


class ExtractionPathSegment:
    @property
    def kind(self) -> str: ...
    @property
    def name(self) -> str: ...
    @property
    def ordinal(self) -> int | None: ...
    @property
    def byte_start(self) -> int | None: ...
    @property
    def byte_end(self) -> int | None: ...
    @property
    def line(self) -> int | None: ...
    @property
    def column(self) -> int | None: ...


class ExtractionOccurrence:
    @property
    def variable(self) -> str: ...
    @property
    def path(self) -> list[ExtractionPathSegment]: ...
    @property
    def source(self) -> ExtractionSource: ...
    @property
    def rendered_text(self) -> str | None: ...


class ExtractionReport:
    @property
    def values(self) -> dict[str, str]: ...
    @property
    def occurrences(self) -> list[ExtractionOccurrence]: ...
    @property
    def confidence(self) -> float: ...
    @property
    def diagnostics(self) -> list[ExtractionDiagnostic]: ...


class ResolveResult:
    @property
    def resolved_path(self) -> str: ...
    @property
    def attempted_paths(self) -> list[str]: ...
    @property
    def ambiguity_candidates(self) -> list[str]: ...


class ComposeResult:
    @property
    def rendered_text(self) -> str: ...
    @property
    def resolved_files(self) -> list[str]: ...
    @property
    def composition_sha256(self) -> str | None: ...
    @property
    def resolve_result(self) -> ResolveResult: ...
    @property
    def warnings(self) -> list[Diagnostic]: ...
    @property
    def variable_sources(self) -> dict[str, str]: ...


class ValidationReport:
    @property
    def ok(self) -> bool: ...
    @property
    def warnings(self) -> list[Diagnostic]: ...
    @property
    def errors(self) -> list[Diagnostic]: ...
    @property
    def resolve_result(self) -> ResolveResult: ...
    @property
    def check_state(self) -> str | None: ...


class LintReport:
    @property
    def schema_version(self) -> str: ...
    @property
    def payload(self) -> dict[str, Any]: ...
    @property
    def diagnostics(self) -> list[dict[str, Any]]: ...


class VerifyResult:
    @property
    def clean(self) -> bool: ...
    @property
    def resolved_template_path(self) -> str: ...
    @property
    def deployed_path(self) -> str: ...
    @property
    def rendered_text(self) -> str: ...
    @property
    def deployed_text(self) -> str: ...
    @property
    def diff(self) -> str | None: ...
    @property
    def warnings(self) -> list[Diagnostic]: ...


class NamedTemplateAsset:
    @staticmethod
    def create(template_name: str, template_text: str) -> NamedTemplateAsset | ScError: ...
    @property
    def template_name(self) -> str: ...
    @property
    def template_text(self) -> str: ...


class LoadedTemplateRequest:
    @staticmethod
    def create(
        template_name: str,
        template_text: str,
        context: dict[str, Any],
        supporting_templates: list[NamedTemplateAsset] | None = None,
    ) -> LoadedTemplateRequest | ScError: ...


class RenderedArtifact:
    @property
    def rendered(self) -> str: ...
    @property
    def template_name(self) -> str: ...


class Frontmatter:
    @property
    def pass_number(self) -> int: ...
    @property
    def required_variables(self) -> list[VariableName]: ...
    @property
    def defaults(self) -> dict[str, Any]: ...
    @property
    def metadata(self) -> dict[str, Any]: ...
    @property
    def diagnostics(self) -> list[Diagnostic]: ...


class ParsedTemplate:
    @property
    def frontmatter(self) -> Frontmatter | None: ...
    @property
    def passes(self) -> list[Frontmatter]: ...
    @property
    def body(self) -> str: ...


class ExpandedTemplate:
    @property
    def text(self) -> str: ...
    @property
    def resolved_files(self) -> list[str]: ...
    @property
    def composition_sha256(self) -> str | None: ...
    @property
    # Legacy compatibility view: returns only the outermost frontmatter block
    # for each file. Use `frontmatter_passes` for the complete multi-pass data.
    def frontmatters(self) -> list[tuple[str, Frontmatter | None]]: ...
    @property
    def frontmatter_passes(self) -> list[tuple[str, list[Frontmatter]]]: ...
    @property
    def include_chains(self) -> dict[str, list[str]]: ...


class FrontmatterInitResult:
    @property
    def target_path(self) -> str: ...
    @property
    def frontmatter_text(self) -> str: ...
    @property
    def discovered_variables(self) -> list[VariableName]: ...
    @property
    def changed(self) -> bool: ...
    @property
    def would_change(self) -> bool: ...


class WriteResult:
    @property
    def output_path(self) -> str | None: ...
    @property
    def bytes_written(self) -> int | None: ...
    @property
    def would_change(self) -> bool | None: ...
    @property
    def appended(self) -> bool: ...


class InitResult:
    @property
    def prompts_dir(self) -> str: ...
    @property
    def gitignore_updated(self) -> bool: ...
    @property
    def scanned_templates(self) -> list[str]: ...
    @property
    def recommendations(self) -> list[Diagnostic]: ...
    @property
    def validation_passed(self) -> bool: ...


class Renderer:
    def __init__(self) -> None: ...
    @classmethod
    def with_delimiters(cls, open: str, close: str) -> Renderer | ScError: ...
    def render(self, template: str, context: dict[str, Any]) -> str | ScError: ...
    def render_named(self, name: str, template: str, context: dict[str, Any]) -> str | ScError: ...


BUILTIN_VARIABLE_NAMES: list[str]


# compose(), compose_file() and render_loaded_template() apply the CLI's
# checked-render contract: a JSON template (by extension) whose output is not
# one complete JSON document returns ScError ERR_RENDER_JSON_MALFORMED.
def compose(request: ComposeRequest) -> ComposeResult | ScError: ...
def compose_multi_pass(
    request: ComposeRequest,
    *,
    passes: Sequence[dict[str, Any]] | None = (),
) -> ComposeResult | ScError: ...


def compose_file(request: ComposeRequest) -> ComposeResult | ScError: ...
def validate(request: ComposeRequest, *, check_render: bool | None = False, passes: Sequence[Mapping[str, Any]] | None = None) -> ValidationReport | ScError: ...
def verify(
    request: ComposeRequest,
    deployed_path: str | PathLike[str],
    *,
    passes: Sequence[Mapping[str, Any]] | None = None,
    builtin_vars: Sequence[tuple[str, str]] | None = (),
) -> VerifyResult | ScError: ...
def resolve_template_path(request: ComposeRequest) -> ResolveResult | ScError: ...
def resolve_profile(request: ComposeRequest) -> ResolveResult | ScError: ...
def render_template(template: str, context: dict[str, Any]) -> str | ScError: ...
def extract_variables(
    template: str,
    rendered: str,
    *,
    format: Literal["xml", "json", "yaml", "toml", "raw"] | None = "xml",
    include: list[str] | None = None,
    exclude: list[str] | None = None,
) -> ExtractionReport | ScError: ...


XmlPathSegment = ExtractionPathSegment
def render_loaded_template(request: LoadedTemplateRequest) -> RenderedArtifact | ScError: ...
def parse_template_document(input: str) -> ParsedTemplate | ScError: ...
# Expects fully resolved per-pass contexts and applies each pass header's
# frontmatter defaults beneath caller-supplied values. Use compose() for
# request/policy resolution, validation, and variable-source tracking.
def render_all(
    parsed: ParsedTemplate,
    contexts: list[tuple[int, dict[str, Any]]],
) -> str | ScError: ...
def expand_includes(
    template_path: str | PathLike[str],
    root: str | PathLike[str],
    policy: ComposePolicy | None = None,
) -> ExpandedTemplate | ScError: ...
def frontmatter_init(
    path: str | PathLike[str],
    force: bool | None = False,
    dry_run: bool | None = False,
) -> FrontmatterInitResult | ScError: ...
def collect_variables(
    *,
    var: Sequence[str] | None = (),
    env_prefix: str | None = None,
    env: Mapping[str, str] | None = None,
) -> dict[str, Any] | ScError: ...
def load_var_file(path: str | PathLike[str]) -> dict[str, Any] | ScError: ...
def template_init(
    path: str | PathLike[str],
    passes: Sequence[tuple[int, Mapping[str, str]]],
    *,
    force: bool | None = False,
    dry_run: bool | None = False,
) -> FrontmatterInitResult | ScError: ...
def write_composed(
    result: ComposeResult,
    *,
    output: str | PathLike[str] | None = None,
    dry_run: bool | None = False,
    append: bool | None = False,
) -> WriteResult | ScError: ...
def init_workspace(root: str | PathLike[str], dry_run: bool | None = False) -> InitResult | ScError: ...
def load_allowed_roots(start: str | PathLike[str]) -> EffectiveRoots | ScError: ...
def validate_input_value(value: Any) -> None | ScError: ...
def input_value_from_yaml(input: str) -> Any | ScError: ...
def to_forward_slash(path: str | PathLike[str]) -> str | ScError: ...
def discover_tokens(text: str) -> list[VariableName] | ScError: ...
def discover_tokens_with_brace_count(
    text: str, brace_count: int
) -> list[VariableName] | ScError: ...
def discover_all_pass_tokens(parsed: ParsedTemplate) -> dict[int, list[VariableName]] | ScError: ...


class TemplateMeta:
    @property
    def name(self) -> str: ...
    @property
    def path(self) -> str: ...
    @property
    def description(self) -> str | None: ...
    @property
    def version(self) -> str | None: ...


class Example:
    @property
    def name(self) -> str: ...
    @property
    def path(self) -> str: ...
    @property
    def description(self) -> str | None: ...
    @property
    def version(self) -> str | None: ...
    @property
    def required_variables(self) -> list[str] | None: ...
    @property
    def sample_vars(self) -> str | None: ...


class TemplatePack:
    @property
    def root(self) -> str: ...
    @property
    def template_path(self) -> str: ...
    @property
    def input_defaults(self) -> dict[str, Any]: ...


class TemplateAddResult:
    @property
    def name(self) -> str: ...
    @property
    def source(self) -> str: ...
    @property
    def destination(self) -> str: ...
    @property
    def changed(self) -> bool: ...


def list_examples(*, data_dir: str | PathLike[str] | None = None) -> list[Example] | ScError: ...
def suggest_example(name: str, *, data_dir: str | PathLike[str] | None = None) -> str | None | ScError: ...
def get_example(name: str, *, data_dir: str | PathLike[str] | None = None) -> TemplatePack | None | ScError: ...
def list_templates(*, templates_dir: str | PathLike[str] | None = None) -> list[TemplateMeta] | ScError: ...
def get_template(name: str, *, templates_dir: str | PathLike[str] | None = None) -> TemplatePack | None | ScError: ...
def add_template(source: str | PathLike[str], *, name: str | None = None, templates_dir: str | PathLike[str] | None = None) -> TemplateAddResult | ScError: ...
def lint_templates(templates: Sequence[str | PathLike[str]] | None = (), *, root: str | PathLike[str] | None = ".") -> LintReport | ScError: ...


class ReportsInitResult:
    @property
    def workspace_root(self) -> str: ...
    @property
    def created_paths(self) -> list[str]: ...


class ReportsSmokeResult:
    @property
    def report_id(self) -> str: ...
    @property
    def kind(self) -> str: ...
    @property
    def produced_at(self) -> str: ...
    @property
    def status(self) -> str: ...
    @property
    def entrypoint(self) -> str: ...
    @property
    def metadata(self) -> str: ...
    @property
    def artifacts(self) -> list[str]: ...
    @property
    def archived_artifacts(self) -> list[str]: ...
    @property
    def warnings(self) -> list[dict[str, Any]]: ...


class ReportIndex:
    @property
    def report_count(self) -> int: ...
    @property
    def entries(self) -> list[dict[str, Any]]: ...


class ReportVerifyResult:
    @property
    def required_count(self) -> int: ...
    @property
    def verified_count(self) -> int: ...


class ReportCatalog:
    @property
    def catalog_path(self) -> str: ...
    @property
    def report_count(self) -> int: ...
    @property
    def reports(self) -> list[dict[str, Any]]: ...


class RenderManyResult:
    @property
    def output_count(self) -> int: ...
    @property
    def manifest_path(self) -> str: ...
    @property
    def entries(self) -> list[dict[str, Any]]: ...
    @property
    def generated_outputs(self) -> list[str]: ...


class MaterializedReport:
    @property
    def report_id(self) -> str: ...
    @property
    def kind(self) -> str: ...
    @property
    def produced_at(self) -> str: ...
    @property
    def status(self) -> str: ...
    @property
    def entrypoint(self) -> str: ...
    @property
    def metadata(self) -> str: ...
    @property
    def artifacts(self) -> list[str]: ...
    @property
    def archived_artifacts(self) -> list[str]: ...


class PublishManifestResult:
    @property
    def manifest_path(self) -> str: ...
    @property
    def report_count(self) -> int: ...
    @property
    def manifest(self) -> dict[str, Any]: ...


def reports_init(root: str | PathLike[str]) -> ReportsInitResult | ScError: ...
def reports_smoke(root: str | PathLike[str], *, fixture: str | PathLike[str], vars: str | PathLike[str], archive: bool | None = False) -> ReportsSmokeResult | ScError: ...
def reports_index(root: str | PathLike[str]) -> ReportIndex | ScError: ...
def reports_verify(root: str | PathLike[str]) -> ReportVerifyResult | ScError: ...
def report_catalog(root: str | PathLike[str]) -> ReportCatalog | ScError: ...
def report_render_many(root: str | PathLike[str], *, id: str, glob: str, output_dir: str | PathLike[str], template: str | None = None, family: str | None = None) -> RenderManyResult | ScError: ...
def reports_finalize(root: str | PathLike[str], *, report_id: str, kind: str, status: str | None = "pass", entrypoint: str | PathLike[str], artifacts: Sequence[str | PathLike[str]] | None = (), archive: bool | None = False) -> MaterializedReport | ScError: ...
def reports_render_spec(root: str | PathLike[str], *, spec_path: str | PathLike[str], archive: bool | None = False) -> ReportsSmokeResult | ScError: ...
def reports_publish_manifest(root: str | PathLike[str]) -> PublishManifestResult | ScError: ...
