# SC-Compose Architecture

> Status: Active Release Baseline
> Product: `sc-composer` (library), `sc-compose` (CLI), `sc-sha` (hash library), and the `bindings/python`, `bindings/sc-sha-python`, `bindings/sc-sha-go`, and `bindings/sc-sha-csharp` adapters
> Document role: Normative release architecture for all in-repo packages

This document supersedes the prior high-level placeholder. It is the normative
release architecture baseline for `sc-compose` v1.4.1.

## 1. Architectural Intent

This document defines the required architecture of `sc-composer`,
`sc-compose`, `sc-sha`, and the Python, Go and C# adapters for release work. It is not
a description of the current
implementation.

The goals are:

- one implementation of prompt and template composition semantics,
- deterministic outputs and diagnostics,
- runtime-agnostic library behavior,
- a thin CLI over library APIs,
- clear separation between reusable core logic and integration-specific edges.

## 2. Boundary Diagram

```text
                    outside this repo
   +-----------------------------------------------+
   | ATM adapter / other host integration          |
   | - builds ComposeRequest                       |
   | - calls render_template() or Renderer         |
   | - may inject an observer implementation       |
   +-------------------------+---------------------+
                             |
                             v
                  +-------------------------------+
                  |          sc-compose           |
                  |   CLI / UX / logger wiring    |
                  +-----------+-------------------+
                              | uses concrete logger
                              v
                  +-------------------------------+
                  |       sc-observability        |
                  |   Logger + file/console sinks |
                  +-------------------------------+
                              ^
                              | injects CLI-owned observer adapter
                              |
                  +-----------+-------------------+
                  |         sc-composer           |
                  | core composition API +        |
                  | local observer hook layer     |
                  +-----------+-------------------+
```

ATM-specific integration attaches above the workspace boundary. `sc-composer`
never imports ATM types, defines its observer hooks locally, and receives
concrete logging behavior through trait injection rather than a direct
dependency on `sc-observability`.

## 3. Crate Layout

### 3.1 `sc-composer`

`sc-composer` is the core library crate. It owns:

- template parsing,
- frontmatter parsing and normalization,
- include expansion,
- variable discovery and validation,
- resolver policy evaluation,
- rendering,
- composition pipeline assembly,
- diagnostics production,
- reusable workspace helpers for initialization tasks.

### 3.2 `sc-compose`

`sc-compose` is the CLI binary crate. It owns only:

- argument parsing,
- command dispatch,
- output formatting,
- exit-code mapping,
- CLI-facing observability wiring,
- bundled CLI feature manuals and the `reference` command (`help_topics`
  module: one ordered `(topic_name, content)` registry, each entry's content
  embedded from a single `crates/sc-compose/docs/manual/<topic>.md` file via
  `include_str!`; no per-topic Rust modules or hand-written string constants;
  manual sources live inside the crate directory, not under top-level
  `docs/`, because `cargo package`'s isolated verify build cannot see files
  outside the package root). `sc-composer` and `bindings/python` do not
  define, import, or mutate manual-topic metadata.

Every other feature (pack discovery, storage and metadata, `templates add`,
`--var-file`, `render --append` I/O validation, `template-init`, reports) is owned by the library named in
[CLI feature ownership](#cli-feature-ownership).

### 3.3 `bindings/python`

`bindings/python` is the Python-facing adapter package. It owns:

- PyO3 wrapper classes and functions,
- maturin packaging metadata,
- Python type stubs and `py.typed` markers,
- Python wheel smoke tests,
- Python-facing request/result shims over `sc-composer`.

It must remain an adapter layer only; it does not reimplement composition or
validation behavior.

### 3.4 `sc-sha`

`sc-sha` is the standalone pure-computation crate for content and composition
identity, and for order-independent sets of items. It owns the published hash operations and their input
validation/encoding contracts; it has no filesystem, template, CLI, or ATM
behavior.

### 3.5 `bindings/sc-sha-go`

`bindings/sc-sha-go` is the generated UniFFI Go adapter for the public
`sc-sha` operations. Its interface file and native library also serve C# (3.5a). It owns Go-facing generated types, CGo/native artifact
selection, and Go consumer packaging. It depends only on `sc-sha`; it does not
depend on `sc-composer`, `sc-compose`, the Python adapter, or ATM/runtime code.
The adapter follows [ADR-0020: Generated Go Binding Strategy](adrs/0020-generated-go-binding-strategy.md),
which is **Accepted**. Consumers download and extract the target-specific
release bundle before building; `go get` alone does not provide the native
library.

#### Go-native release ownership

[ADR-0022](adrs/0022-go-native-module-peer-package.md) assigns release
orchestration to the versioned `sc-publish` `go-native-module` peer package.
`sc-compose` installs its helper and test asset unchanged, and owns only the
consumer facts in [`release/go-native-module.toml`](../release/go-native-module.toml).
The helper derives the supported release matrix from the binding contract and
stages exactly Linux amd64, macOS arm64, and Windows GNU amd64 bundles. This
keeps generated binding code separate from release orchestration: the binding
owns its module and native-target contract, while the peer package owns matrix
selection, staging, and version-lockstep validation.

#### Cross-target verification

The shipped Go contract (`native_loader.go`) links `libsc_sha_go.a` for six
coordinates, with Windows as `x86_64-pc-windows-gnu` (amd64) and
`aarch64-pc-windows-gnullvm` (arm64). The required cross-check for that
contract is `just check-sc-sha-go-cross`, which runs `cargo check -p sc-sha-go`
for exactly those two triples. The msvc `cargo xwin` checks (`check.xwin`,
`clippy.xwin`) verify the Windows CLI contract, not the Go one, and do not
satisfy it.

These are compile-time checks only. Linking and running Go is a manual
preflight step (ANC-023, FR-25.4): the host-native `go test` runs through
`just prepare-sc-sha-go-native` on the operator's host, and the recorded run to
date is darwin/arm64 only. The other five coordinates are covered by the Python
fixture tests plus `cargo check`; the Linux `-lpthread` and Windows static link
libraries are therefore not executed in CI or in manual preflight until a host
of that coordinate runs the Go test.

### 3.5a `bindings/sc-sha-csharp`

The C# package `ScSha`: generated source, one compiler-support file for
`netstandard2.1`, and the native library of `bindings/sc-sha-go` for six
targets under `runtimes/`. It has no Rust crate and no package dependencies.
`.github/workflows/csharp-package.yml` builds and tests it;
`nuget-publish.yml` publishes it. Both belong to this repository, not to the
`sc-publish` kit. See ADR-0020 section 5a and FR-25.5.

### 3.6 `sc-composer-beads`

`sc-composer-beads` is the host-neutral Beads formula-composition library. It
owns the versioned request/receipt contract, deterministic render-to-`bd`
stage ordering, authorization checks, and direct executable invocation. It
depends on `sc-composer`, workspace serde/error support, and the approved
`process-wrap` platform-containment dependency. Beads formula parsing,
validation, runtime-variable semantics, and persistent state remain owned by
the `bd` executable. Dolt dirty state is read only through `bd sql` via the
injected runner; the crate invokes no separate Dolt executable.

It must not depend on `sc-compose`, a Python or Go adapter, Beads source or a
Beads database library, ATM/runtime code, or any CLI argument type. The CLI
and foreign-language bindings are callers of this library, never dependencies.

Operations are split by family: `execute.rs` holds request validation,
dispatch and the shared stage helpers; `pour.rs` holds `preview-pour` / `pour`
(registry mode unchanged, plus selection of graph mode for a formula outside
the active registry); `graph.rs` holds the graph engine used by graph-mode pour
and by `preview-attach` / `attach` ([ADR-0023](adrs/0023-beads-attach-and-by-path-pour.md)).
The graph engine:

1. reads the rendered formula through `bd cook <path> --json` (bd's own
   parser; no TOML dependency) and checks the flat-formula subset; `<path>` is
   a private `.sc-compose-input-*` snapshot of the rendered text, shown as the
   public path in receipts and diagnostics (ADR-0023 Errata);
2. computes the planned nodes (attach ids `<parent>.<ref>-<step>`, provenance
   under `sc_compose_graph`) and edges (`needs` -> `blocks`, `relations[]`);
3. reads existing state with `bd show` / `bd dep list` and classifies each node
   and edge (`existing`, to create, conflict, missing edge), refusing before
   any write; only `bd`'s not-found response means absent, and any other read
   failure is `BEADS_GRAPH_READ_FAILED`;
4. when something is missing, writes it as one bd graph plan beside the
   rendered formula and applies it with a single `bd create --graph`
   transaction (`--dry-run` for previews); a no-op writes nothing.

The original graph creation path issues no other mutating `bd` command.
Advanced re-pour uses the resumable sequential updates specified by ADR-0023
and FR-24.34. Graph operations never pass `--var`: structure and values come
from the sc-compose template.

#### Graph revisions

`sc-composer-beads` owns the graph-revision seam and its structured change and
partial-apply results. The CLI and Python adapters pass revision requests and
receipts through without taking over graph planning or write policy. See
[ADR-0023](adrs/0023-beads-attach-and-by-path-pour.md) for the repour contract.

For bounded subprocess output, the library contains the child process tree on
supported platforms: Unix uses a dedicated process group and Windows uses a
Job Object. Other platforms use direct-child termination only, so they make no
descendant-tree cleanup guarantee.

### 3.7 `bindings/sc-composer-beads-python`

`bindings/sc-composer-beads-python` is a thin Maturin/PyO3 adapter over
`sc-composer-beads`. It owns only Python conversion, packaging, and the
versioned request/receipt presentation surface. It must not reimplement Beads
formula validation or process execution.

### 3.8 Dependency Direction

See CLAUDE.md Boundary Rules and boundaries/*/*.toml.

### 3.9 ATM Integration Model

ATM integration is an adapter concern outside this repository.

- An ATM adapter depends on `sc-composer` or `sc-compose`; this repository does
  not depend on ATM crates.

- The adapter constructs `ComposeRequest` values and calls either
  `render_template()` for one-shot usage or the `Renderer` API for
  repeated rendering.
- If ATM needs telemetry, the adapter or CLI injects a sink implementation
  through the library's trait-based observability hooks.
- `sc-composer` never imports ATM types, mailbox abstractions, spool paths, or
  runtime-management helpers.

### 3.10 sc-error

sc-error is the shared error value crate. It owns Error, Class, Code, Severity,
fill, the error_codes! and error_group! macros and the Catalog data the macro
emits, plus the table-test helpers uncovered_classes, duplicate_wires and
conflicting_classes. Codes are equal by wire text and classes by name, and an
error with up to two typed parameters does not allocate (ADR-0029 D10). It depends
only on sc-error-macros, the generator behind error_codes!, which has no
dependencies (ADR-0029 D11). Neither names anything from sc-compose or ATM; every library and
adapter in this repository depends on it (CLAUDE.md rule 17). Both crates are
developed in and published from https://github.com/randlee/sc-error, from 0.2.1 on;
this repository uses the published version (ADR-0029 D12).

## 4. Module Architecture

`sc-composer` should be organized around these modules:

- `frontmatter`
  - parses YAML frontmatter,
  - normalizes omitted fields to schema defaults,
  - exposes typed frontmatter structures.
- `types`
  - defines shared composition data structures such as pass configuration and
    verify result types,
  - centralizes multi-pass request/result shapes that are reused across parser,
    validation, render, and verify code paths.
- `resolver`
  - resolves explicit file paths and profile-mode prompt lookup,
  - records search traces,
  - applies resolver policy.
- `include`
  - expands `@<path>` directives,
  - enforces path confinement,
  - tracks include stack,
  - detects cycles and depth overflow.
- `validation` (context merge and token discovery implemented here, not as
  separate `context.rs`/`tokens.rs` files)
  - merges explicit variables, environment variables, and defaults
    in precedence order (explicit > env > frontmatter defaults),
  - tracks variable origin,
  - applies unknown-variable policy,
  - exposes `discover_tokens(text) -> BTreeSet<VariableName>` for standalone
    token discovery workflows,
  - distinguishes declared, undeclared, missing, and extra variables.
- `render`
  - configures the template engine,
  - exposes the long-lived `Renderer` session type as the primary API for
    repeated rendering,
  - keeps `render_template()` as a one-shot convenience wrapper,
  - renders template content under normal or strict undeclared-token policy.
- `template_ext`
  - exposes shared, case-insensitive template-path classification that removes
    stacked `.j2`/`.jinja2`/`.jinja` suffixes before determining the content
    extension; it keeps renderer auto-escape, checked-render validation, and
    CLI JSON detection in agreement.
- `template_scanner`
  - exposes the shared lexical Jinja variable-expression scanner used by
    library JSON diagnostics and the `sc-compose` template-lint command.
- `directive_inspection`
  - validates raw UTF-8 template bytes with MiniJinja,
  - exposes `inspect_template_directives` and the purpose-built
    `TemplateDirective`/`SourceSpan`/`TemplateDirectiveKind` types,
  - classifies include, import, and from-import statements without exposing
    parser or AST types and without resolving their targets.
- `validate`
  - produces validation reports and diagnostics without writing output.
- `verify`
  - renders templates through all configured passes and compares the result
    against deployed content,
  - returns structured drift-check results for both library callers and the
    CLI wrapper.
- `error`
  - the library's one `sc_error::error_codes!` call (`codes.rs`: seven classes
    `Resolve`, `Include`, `Validation`, `Render`, `Config`, `Extract`, `Notice`
    and every code row), the typed details (`IncludeChain`, `RenderLocation`,
    `RecoveryHints`, the validation diagnostic list) and the free accessors
    that read them (`error_location`, `error_column`, `include_chain`,
    `recovery_hints`, `diagnostics`); maps lower-level failures into stable
    codes and classes.
- `diagnostics`
  - defines diagnostic types,
  - defines the JSON diagnostic schema contract.
- `workspace`
  - implements `frontmatter-init` and `init` logic for reuse by the CLI and any
    future embedded callers.
- `observer`
  - defines the local observer and sink traits used by embedded hosts and the
    CLI,
  - owns the no-op observer used when no caller injects a concrete
    implementation,
  - emits structured composition-stage events,
  - never binds directly to `sc-observability`.

## 5. Resolver Path Policy (FR-5)

Resolver policy must be data-driven and not embedded in CLI-only conditionals.

The policy model must express:

- runtime name,
- profile kind,
- ordered candidate directories,
- ordered filename probes,
- ambiguity rules when runtime is omitted.

### 5.1 Runtime-Specific Directories

- `.claude/agents/`
- `.claude/commands/`
- `.claude/skills/`
- `.hermes/agents/`
- `.hermes/commands/`
- `.hermes/skills/`
- `.codex/agents/`
- `.codex/commands/`
- `.codex/skills/`
- `.gemini/agents/`
- `.gemini/commands/`
- `.gemini/skills/`
- `.opencode/agents/`
- `.opencode/commands/`
- `.opencode/skills/`

### 5.2 Shared Directories

- `.agents/agents/`
- `.agents/commands/`
- `.agents/skills/`

There is no flat shared fallback such as `.agents/<name>`.

### 5.3 Probe Rules

For agent and command prompts, candidate probe order within a directory is:

1. `<name>.md.j2`
2. `<name>.md`
3. `<name>.j2`

For skills, candidate probe order within a directory is:

1. `<name>/SKILL.md.j2`
2. `<name>/SKILL.md`
3. `<name>/SKILL.j2`

### 5.4 Ambiguity Rules

- If a runtime is explicitly provided, only that runtime chain is evaluated.
- If a runtime is omitted, all runtime and shared roots are evaluated.
- If multiple candidates match, resolution fails with an ambiguity diagnostic.
- If exactly one candidate matches, it may be selected without an explicit
  runtime.

## 6. Frontmatter Model (FR-1, FR-2)

Frontmatter is a first-class typed structure.

Target frontmatter shape:

```text
Frontmatter {
  required_variables: Vec<String>,
  defaults: Map<String, InputValue>,
  metadata: Map<String, MetadataValue>,
}
```

Normalization rules:

- If frontmatter exists but omits `required_variables`, normalize to `[]`.
- If frontmatter exists but omits `defaults`, normalize to `{}`.
- If frontmatter uses `input_defaults`, normalize it into `defaults`.
- If frontmatter exists but omits `metadata`, normalize to `{}`.
- If no frontmatter exists, the document has no declarations and no defaults.
- If both `defaults` and `input_defaults` appear, merge both maps, let
  `input_defaults` override overlapping keys, and emit
  `WARN_VAL_CONFLICTING_DEFAULT_SECTIONS`.

Semantic rules:

- `required_variables` declares variables that must exist after context merge.
- `defaults` supplies optional values that may satisfy a required variable.
- `metadata` is descriptive only and does not affect render semantics in the
  initial design.
- An empty sequence is a valid `InputValue` and may satisfy a required
  variable.
- When a referenced or required variable is satisfied by a default instead of
  explicit caller input, validation emits `INFO_VAL_DEFAULT_USED`.

### 6.1. ADR-E1: Recursive Structured Input Contract (2026-07-29)

The historical H2 nested-array restriction is superseded by Sprint E.1. The
shipped contract accepts finite JSON/YAML-compatible arrays and objects at any
depth because `InputValue` already uses `serde_json::Value` and Minijinja can
traverse those values. The top-level var-file object boundary, YAML
string-key rule, and string-only `--var` interface remain unchanged.

Sections 15 and 18 link here for the template-pack and diagnostic implications;
they intentionally do not repeat this decision record.

`InputValue` in H1/H2/E.1 means one of:

- string
- number
- boolean
- null
- object/map with string keys
- finite recursive sequences and objects containing any supported value

Rust type contract:

- `InputValue` is represented as `serde_json::Value`,
- object values with string keys may cross the CLI-to-library boundary,
- nested sequences are accepted at any depth,
- arrays of objects and jagged arrays are supported in E.1,
- object trees may contain scalar leaves, nested objects, and recursive arrays.

Sequence values are recursively validated in E.1:

- sequence members may contain scalars, objects, arrays, or null,
- nested sequences may be jagged and may occur inside object fields,
- object-valued sequence members are supported at every variable path.

Historical H2 boundary and E.1 decision:

- The dated E.1 architecture decision record supersedes the former H2 shape
  restriction. The implementation follows the existing `serde_json::Value`
  representation and Minijinja traversal capability rather than introducing a
  second recursive value model.
- The var-file document remains a top-level JSON/YAML object, YAML map keys
  remain string-only, and `--var key=value` remains string-only.

`MetadataValue` may be any YAML value:

- scalar
- sequence
- mapping

Supporting public newtypes:

- `VariableName`
  - validated variable identifier used by `required_variables`, `defaults`,
    diagnostics, and variable-source maps,
  - prevents accidental use of arbitrary strings in the public API.
- `IncludeDepth`
  - non-negative bounded include-depth value used by include policy and errors.
- `ConfiningRoot`
  - canonicalized root path newtype used by path-confinement checks and
    configuration validation.

## 7. Variable and Token Semantics (FR-2)

The architecture must distinguish these cases:

- declared required variable,
- declared optional variable with a default,
- undeclared referenced token,
- extra provided input variable.

### 7.1 Default Mode

In default mode:

- undeclared referenced tokens are preserved in rendered output,
- undeclared referenced tokens produce diagnostics,
- undeclared referenced tokens are not implicitly promoted to required
  variables.

### 7.2 Strict Mode

In strict mode:

- undeclared referenced tokens are fatal during validation,
- undeclared referenced tokens are fatal during rendering.

### 7.3 Missing Required Variables

Missing required variables remain a separate diagnostic class:

- they fail validation and rendering,
- they are reported with file, line and column when available, and include
  chain.

### 7.4 Built-In Render-Context Tier (FR-2c)

Built-in render-context variables are injected after caller-provided inputs
(explicit `--var` and `--env-prefix`) are merged but before template-owned
defaults take effect. Caller-provided values always win over built-ins.

The built-in set is:

- `TEMPLATE_NAME`
- `HOSTNAME`
- `USERNAME`
- `RENDER_DATE`
- `RENDER_TIMESTAMP`

Merge order is therefore:

1. explicit input variables,
2. environment-derived variables,
3. built-in render-context variables,
4. user-template `input_defaults`,
5. frontmatter defaults.

## 8. Public API Shape (FR-6, FR-7)

The library API should expose explicit request and result types.

Required library surface:

- `resolve_profile(request) -> Result<ResolveResult, ComposeError>`
- `compose(request) -> Result<ComposeResult, ComposeError>`
- `validate(request) -> Result<ValidationReport, ComposeError>`
- `init_workspace(root, options) -> InitResult`
- `frontmatter_init(path, options) -> FrontmatterInitResult`
- `Renderer::render(compiled, context) -> Result<String, RenderError>` as the
  primary repeated-render API
- `Renderer::with_delimiters(open, close) -> Result<Self, RenderError>` as the
  only public renderer-customization seam
- `render_loaded_template(request) -> Result<RenderedArtifact, RenderError>` as
  the runtime-agnostic entry point for callers that already loaded template
  text outside `sc-composer`

ComposeError and RenderError are aliases of sc_error::Error.

Primary render-entrypoint decision:

- `Renderer` is the primary long-lived rendering API because it can retain a
  pre-built `minijinja::Environment` across multiple render operations.
- `render_template()` remains a stable convenience API for one-shot rendering
  and simple callers.
- Callers rendering the same template or environment repeatedly should use
  `Renderer` once implemented rather than paying per-call environment setup and
  AST re-parse cost.

### 8.1 API Ownership Matrix

The rendering and composition surfaces have distinct responsibilities.

| Surface | Owns | Does not own |
| --- | --- | --- |
| `Renderer` | reusable template-engine environment setup plus inline/named rendering over caller-supplied template text and context, including delimiter customization through `with_delimiters(open, close) -> Result<Self, RenderError>` | profile resolution, include expansion, variable validation, block assembly, repository bootstrap, arbitrary third-party engine configuration |
| `compose()` | top-level composition orchestration: resolve, include expansion, validation, built-in context injection, render, and block assembly | direct CLI UX decisions |
| `render_template()` | one-shot rendering entry point for callers that already have template text and context | profile resolution, repository scanning, include expansion, validation, workspace bootstrap |
| `validate()` | validation phase only; returns structured diagnostics without writing output | output generation or file writing |
| `frontmatter_init()` | frontmatter discovery and rewrite helper | template composition pipeline execution |
| `init_workspace()` | repository bootstrap helper | template composition pipeline execution |

### 8.2 Core Request Types

`ComposeRequest`

- `runtime: Option<RuntimeKind>`
- `mode: ComposeMode`
- `root: ConfiningRoot`
- `vars_input: Map<VariableName, InputValue>`
- `vars_env: Map<VariableName, InputValue>`
- `vars_defaults: Map<VariableName, InputValue>`
- `guidance_block: Option<String>`
- `user_prompt: Option<String>`
- `policy: ComposePolicy`

`ComposeMode`

- `Profile { kind: ProfileKind, name: String }`
- `File { template_path: PathBuf }`

Semantics:

- `runtime = None` is valid and enables the omit-runtime search behavior
  defined in the requirements.
- `ComposeMode` is variant-specific and must not be represented as a bag of
  unrelated optional fields.
- In `File` mode, `runtime` may be `None` and is ignored unless a caller wants
  to attach runtime context for logging or policy selection.

`ComposePolicy`

- `strict_undeclared_variables: bool`
- `unknown_variable_policy: UnknownVariablePolicy`
- `unbound_variable_policy: Option<UnknownVariablePolicy>`; when omitted,
  referenced-but-unbound diagnostics inherit `unknown_variable_policy` for
  compatibility, while an explicit value keeps the two policy axes
  independent
- `max_include_depth: IncludeDepth`
- `allowed_roots: Vec<ConfiningRoot>`
- `resolver_policy: ResolverPolicy`
- `passes: Vec<PassConfig>`

`PassConfig`

- `pass_number: u8`
- `required_variables: Vec<VariableName>` (carried, not enforced: required
  variables are enforced from template frontmatter only)
- `defaults: Map<VariableName, InputValue>`
- `metadata: Map<String, MetadataValue>`

`LoadedTemplateRequest`

- `template_name: String`
- `template_text: String`
- `context: BTreeMap<String, serde_json::Value>`

`RenderedArtifact`

- `rendered: String`
- `template_name: String`

`ParsedTemplate`

- `passes: Vec<Frontmatter>`
- `body: String`

Compatibility rule:

- the existing `frontmatter() -> Option<&Frontmatter>` accessor remains the
  compatibility seam for current callers,
- single-header templates preserve existing semantics,
- stacked templates may define `frontmatter()` as the first (outermost) pass
  while `passes` exposes the full multi-pass structure.

### 8.3 Core Result Types

`ResolveResult`

- `resolved_path: PathBuf`
- `attempted_paths: Vec<PathBuf>`
- `ambiguity_candidates: Vec<PathBuf>`

`ComposeResult`

- `rendered_text: String`
- `resolved_files: Vec<PathBuf>`
- `resolve_result: ResolveResult`
- `variable_sources: Map<VariableName, VariableSource>`
- `warnings: Vec<Diagnostic>`

`ValidationReport`

- `ok: bool`
- `warnings: Vec<Diagnostic>`
- `errors: Vec<Diagnostic>`
- `resolve_result: ResolveResult`

ComposeError is an alias of sc_error::Error; class() is one of Resolve,
Include, Validation, Render, Config, Extract, Notice.

`FrontmatterInitResult`

- `target_path: PathBuf`
- `frontmatter_text: String`
- `discovered_variables: Vec<VariableName>`
- `changed: bool`
- `would_change: bool`

Template-init contract:

- `template-init` consumes an input file plus one or more pass-scoped variable
  maps from the CLI wrapper.
- Replacement planning sorts all pass-scoped
  literal values globally longest-first, with higher pass numbers breaking ties,
  so specific strings are reserved before substrings anywhere in the file.
- Generated headers are emitted in outer-to-inner order and include `pass: N`
  only when the output must remain genuinely multi-pass.
- If the resulting template is effectively single-pass, the emitted header is
  normalized back to the shipped `1.2.x` single-header shape:
  `required_variables`, `defaults: {}`, `metadata: {}`, and no `pass: 1`.
- `template-init` is owned by the library named in
  [CLI feature ownership](#cli-feature-ownership).

`InitResult`

- `prompts_dir: PathBuf`
- `gitignore_updated: bool`
- `scanned_templates: Vec<PathBuf>`
- `recommendations: Vec<Diagnostic>`
- `validation_passed: bool`

Entrypoint contract:

- `compose(request) -> Result<ComposeResult, ComposeError>`
- `validate(request) -> Result<ValidationReport, ComposeError>`
- `resolve_profile(request) -> Result<ResolveResult, ComposeError>`
- `Diagnostic` is not a failure type. Diagnostics describe warnings and
  user-actionable validation findings; `ComposeError` describes operation
  failure.

### 8.4 Known-Template Reverse Extraction (FR-16, ADR-0011)

The known-template reverse-extraction API is a pure `sc-composer` capability
defined by [ADR-0011](adrs/0011-reverse-extract-known-template-contract.md).
It accepts template and rendered text in memory and returns a generic
`ExtractionReport` containing string values, structural occurrence evidence,
report-level confidence, and typed diagnostics. The initial format adapter is
XML; the generic occurrence/path/source types are part of the public contract
so later XML matching can specialize them without creating a second report
model.

The API distinguishes invalid requests, malformed XML, unsupported syntax, and
ambiguous structure with canonical diagnostic codes. A repeated variable at
distinct structural occurrences is ambiguous and must not silently replace an
entry in the recovered value map. File I/O, CLI parsing, unknown-template
identification, loop or branch reconstruction, JSON/Markdown extraction, and
typed-value inference remain outside this contract.

A dotted expression is object-field access, not a literal variable
identifier, and Phase G only supports the scalar (flat) variable subset.
Extraction parses each `{{ expression }}` into a `VariableName` for
occurrence tracking, but the shared `VariableName` grammar (also used by
composition/rendering token discovery) permissively accepts `.` as an
ordinary name character. The extraction call site must reject any parsed
variable containing `.` as unsupported syntax (`ERR_EXTRACT_UNSUPPORTED`)
before it reaches the report; Phase G.7 will add this check locally to the
extraction XML adapter without changing `VariableName`'s shared grammar or
its use in composition/rendering.

The Python adapter exposes this in-memory report through
`extract_variables(template, rendered, *, format="xml", include=None,
exclude=None)`. XML remains the backward-compatible default, while the
approved JSON adapter selects the same shared extraction entry point with
`format="json"`. Its report and provenance objects are wrappers over the
`sc-composer` values. A fatal extraction condition is returned as the wheel's
`ScError` value with the library's code, details and hints unchanged
(ADR-0029 D9); Python does not implement a second extraction algorithm.

This capability is implemented from scratch in the production Rust library,
Python adapter, and CLI. Prior reverse-extraction research informs the
contract and its intentional boundaries, while the committed cross-surface
corpus provides regression evidence. The research harness is not part of the
product interface or a runtime dependency.

Phase-H planning records the three in-scope real-customer format candidates
from issue #193: JSON, YAML, and TOML adapters. XML mixed-content extraction
and a narrow non-XML preamble policy remain outside Phase H and are owned by
Phase I. [ADR-0012](adrs/0012-phase-h-reverse-extraction-extension-gates.md)
now records the accepted format-specific path/source contract and malformed-
input policy. Cross-surface evidence remains required before any adapter is
delivered. The generic report model may be extended, but the library/CLI/Python
ownership boundary and Phase-G fail-closed XML behavior remain unchanged while
H.2 through H.8 implement, harden, and validate the accepted extensions. H.8
is the phase-ending remediation gate and does not reopen H.7's settled QA
findings.
The stable cross-format diagnostic inventory is maintained in
[`docs/error-code-registry.md`](error-code-registry.md) and is part of the H.1
contract rather than an implementation-time choice.

The format adapters do not own independent placeholder matchers. The accepted
H.1 design defines the internal migration seam from the current XML
value-matching path to a shared raw-text matching core. That core owns
delimiter scanning, template-segment parsing, static-prefix/suffix matching,
capture boundaries,
and adjacent-variable ambiguity handling. Format adapters own structural
parsing, occurrence paths, provenance, and format-specific diagnostics, then
delegate candidate-value matching to the shared core. XML remains the first
consumer of the extracted seam, followed by JSON, YAML, and TOML.

The shared core is also the architectural foundation for a future
customer-facing best-effort/degraded-parse mode and a cross-format raw-text
mode for arbitrary text such as Markdown. Those modes are not exposed or
implemented in Phase H; the future mode must reuse this seam rather than
require another matcher rewrite.

H.6 closure evidence is recorded in
[`docs/phase-H/evidence/h-6-cross-format-campaign.json`](phase-H/evidence/h-6-cross-format-campaign.json)
and its generated multi-worker report package under `site/reports/`. The
campaign proves equivalent JSON/YAML/TOML report semantics across library,
CLI, and Python surfaces, while preserving the explicit Phase-H boundary that
XML mixed-content and dirty-prefix handling belong to Phase I.
The H.6 execution record is bounded local evidence rather than a distributed
agent campaign; its report and summary must retain that caveat.

### 8.5 Phase-I Raw-Text and Boundary Extensions (FR-17–FR-21, ADR-0013)

Phase I extends the generic extraction bridge without introducing a second
report model or matcher. The accepted contract is defined by
[ADR-0013](adrs/0013-phase-i-raw-text-and-input-safety.md).

The Rust format selector adds `ExtractFormat::Raw`. The dispatching path and
source sums add `Raw(RawPathSegment)` and `Raw(RawExtractionSource)` variants,
where `RawPathSegment` stores zero-based half-open rendered byte offsets and
one-based line/column coordinates, and `RawExtractionSource::TextSpan` marks
the provenance. `sc-compose` maps `--format raw`; Python maps
`format="raw"`; both call `sc_composer::extract` and do not implement matching.

Raw mode is known-template, in-memory text matching for Markdown and other
unstructured text. It uses the H shared matcher, applies include/exclude
filters before report construction while retaining filtered variables for
neighboring capture matching, and uses only the stable raw diagnostic set
`ERR_ARGUMENT`, `ERR_EXTRACT_TEMPLATE_UNSUPPORTED`,
`ERR_EXTRACT_AMBIGUOUS`, and `WARN_EXTRACT_LOW_CONFIDENCE`.

XML's Phase-I structural extension allows one full element-content placeholder
to capture text plus approved child markup using deterministic canonical child
serialization. A separate rendered-only normalizer accepts a bounded leading
text/whitespace preamble before one XML document, preserves allowed prolog
constructs, and emits `WARN_EXTRACT_DIRTY_PREFIX_STRIPPED` when it removes
bytes. It rejects unmatched/truncated markup, malformed suffixes, multiple
roots, second documents, post-root content, and DTDs.

I.3 emits `ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH` when rendered child markup
falls outside the approved template structure, `ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED`
when extraction would require unsupported control-flow reconstruction, and
`ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME` for dynamic element names. These stable
codes keep XML structural rejection distinct from generic malformed or
unsupported extraction failures.

Validation token discovery recognizes the listed Jinja loop-context names only
inside active `for` scopes; `loop` outside a loop and arbitrary dotted names
remain ordinary validation inputs. Var-file decoding rejects YAML merge keys
with `ERR_CONFIG_VARFILE` and a source line/column before tagged-value
unwrapping, so inherited fields cannot disappear silently; callers recover by
writing the mapping explicitly. These changes are Phase-I runtime work and are
not retroactive claims about the completed Phase-H implementation.

## 9. Include and Frontmatter Merge Rules (FR-3)

The include graph is evaluated deterministically.

Merge behavior:

- required-variable declarations from included files participate in validation
  of the overall composition result,
- defaults from included files participate in context construction,
- parent-file defaults override defaults from included files,
- environment-derived variables override all defaults,
- explicit input variables override environment-derived values and defaults.

Metadata behavior:

- metadata from included files does not affect rendering,
- metadata may be retained in trace structures in a future API, but metadata is
  not part of current render semantics.

## 10. Diagnostics Model (FR-8)

Diagnostics are structured records used by both the library and CLI.

Required fields:

- `code`
- `message`
- `path`
- `line`
- `column`
- `include_chain`
- `severity`

The JSON representation must be versioned. The version belongs to the schema
contract, not to any single CLI command.

Top-level diagnostics envelope (payload fields are command-specific; `"valid"`
shown here matches the `validate` command — see §13.1 for per-command schemas):

```json
{
  "schema_version": "1",
  "payload": {
    "valid": false
  },
  "diagnostics": [
    {
      "severity": "error",
      "code": "ERR_VAL_MISSING_REQUIRED",
      "message": "missing required variable: name",
      "path": "templates/example.md.j2",
      "line": 12,
      "column": 4,
      "include_chain": []
    }
  ]
}
```

Minimal diagnostic record:

```json
{
  "severity": "info",
  "code": "INFO_VAL_DEFAULT_USED",
  "message": "variable name not provided, using default: \"world\"",
  "location": "templates/example.md.j2"
}
```

## 11. Error Model (FR-7, FR-8)

`sc-composer` exposes the shared `sc_error::Error` value.

Required error classes:

- Resolve
- Include
- Validation
- Render
- Config
- Extract
- Notice

Error requirements:

- every canonical error carries an underlying `source()` cause chain when one
  exists,
- include-related errors carry the include chain when applicable, available
  through `include_chain(&Error)`,
- configuration and validation failures may carry structured recovery hints
  through `RecoveryHints` and `recovery_hints(&Error)`,
- validation diagnostics remain available through `diagnostics(&Error)`; source
  locations are available through `error_location(&Error)` and
  `error_column(&Error)`,
- recovery hints must remain structured data rather than prose-only strings.

CLI boundary rule:

- `sc-compose` may wrap library errors with `anyhow` or `eyre` at the command
  boundary,
- `sc-composer` public APIs must return `sc_error::Error`, not
  `anyhow::Error` or third-party engine error types.

## 12. Request Lifecycle (FR-2, FR-3, FR-6)

For `compose` and `validate`, the target lifecycle is:

1. Resolve explicit path or profile path.
2. Read the root template file.
3. Parse frontmatter and body.
   - For multi-pass templates, continue parsing only while the next bytes at
     the current cursor begin another leading header. Later `---` lines in the
     body remain literal content.
4. Expand includes while enforcing path and depth policy.
5. Merge frontmatter declarations and include-derived declarations.
6. Discover referenced variables from the expanded template graph.
7. Merge context in precedence order:
   - explicit input,
   - environment,
   - defaults.
8. Apply validation policy:
   - missing required variables,
   - undeclared referenced tokens,
   - extra provided variables.
9. Render in normal or strict mode according to policy.
   - When `policy.passes` or parsed stacked headers indicate nested-template
     rendering, render outer-to-inner, using pass-specific delimiters and
     `protect_higher_braces`-style higher-brace protection between passes.
10. Assemble final output blocks.
11. Return composed output or validation report with diagnostics and trace data.

Internal lifecycle encoding:

- the composition pipeline must preserve the documented ordering of resolve,
  parse, include expansion, validation, render, and output assembly,
- internal helpers may use staged data structures to make ordering violations
  difficult to represent,
- the initial release does not expose a public typestate API or a public
  `pipeline` module.

## 13. CLI Command Architecture (FR-6, FR-7)

`sc-compose` should be a command router over library operations.

Command mapping:

- `render` -> `compose`
- `resolve` -> `resolve_profile`
- `validate` -> `validate`
- `bead` -> `execute_bead_request`
- `frontmatter-init` -> `frontmatter_init`
- `template-init` -> see [CLI feature ownership](#cli-feature-ownership)
- `init` -> `init_workspace`
- `verify` -> `verify`
- `extract` -> `extract`
- `observability-health` -> CLI logger initialization, then `Logger::health()`
- `examples list` -> list bundled example packs
- `examples <name>` -> resolve the bundled example-pack file, merge pack
  `input_defaults`, then `compose`
- `templates list` -> list user template packs
- `templates add` -> copy a source file or directory into the user template
  root as one pack
- `templates <name>` -> resolve the user pack entry template, merge pack
  `input_defaults`, then `compose`
- `reports init` -> initialize the shared report scaffold and starter catalog
- `reports smoke` -> run the shared smoke fixture render path and emit the
  smoke latest-artifact set
- `reports finalize` -> materialize one producer-owned report artifact set into
  the shared sidecar and archive shape
- `reports render-spec` -> parse one TOML semantic spec and emit one Mermaid
  latest-artifact set
- `reports index` -> aggregate and summarize latest report entrypoints from the
  report catalog
- `reports verify` -> verify required report artifacts exist for the catalog
- `reports publish-manifest` -> emit one machine-readable publish handoff from
  current latest report outputs
- `help [topic]` / `help --list` -> CLI-owned `help_topics` registry lookup
  (no library call; see FR-22)

The CLI must not reimplement core composition semantics. If a command requires
logic useful to non-CLI callers, that logic belongs in the library.

Command-specific rules:

- `render`
  - accepts `file` mode and `profile` mode,
  - requires `--file <path>` in file mode,
  - accepts optional guidance and user prompt blocks,
  - writes to stdout by default unless an output path is chosen; with an output path nothing is written to stdout (ADR-0026 D4).
- `resolve`
  - is defined for `profile` mode only,
  - fails for `file` mode.
- `validate`
  - uses the same resolver and include graph as `render`,
  - never writes rendered output.
- `frontmatter-init`
  - rewrites or inserts frontmatter for a single target file,
  - uses token discovery but does not render the file.
- `template-init`
  - rewrites a single target file into a single-pass or multi-pass template,
  - accepts one or more `--pass N` groups with pass-scoped `--var` and
    `--var-file` inputs,
  - honors `--force` for existing frontmatter/template rewrites,
  - honors `--dry-run` without writing the rewritten file,
  - returns exit code `3` when requested literal values are not found because
    that outcome is a usage/configuration failure rather than a successful
    drift result.
- `init`
  - performs repository bootstrap and validation-oriented scanning.
- `verify`
  - compares one deployed file against the rendered output of `--against
    <template>`,
  - accepts `--quiet` to suppress diff body output,
  - accepts `--builtin-var KEY=VALUE` overrides for deterministic builtin
    values,
  - accepts pass-scoped `--pass N` groups with per-pass `--var` and
    `--var-file` inputs when `--all` is used,
  - returns exit `0` when clean, exit `1` when drift is detected, and exit
    `2` or `3` for genuine validation/render or usage/configuration failures.
- `observability-health`
  - reads logger health state without mutating composition behavior,
  - prints a human-readable health summary by default,
  - emits `LoggingHealthReport` under `--json` as defined in section 19.3.
- `examples list` and `templates list`
  - enumerate entries under their respective roots,
  - surface normalized flat example names or template directory names as pack
    names,
  - emit stable JSON payloads containing `name` and absolute `path`,
  - may append `template.json` `description` and `version` in human-readable
    text output for templates when present.
- `templates add`
  - accepts a single file or directory source,
  - creates one pack directory in the user template root,
  - uses the explicit `[name]` when provided,
  - otherwise uses the source directory name for directory input or the
    normalized template filename for file input,
  - fails if the target pack name already exists,
  - does not merge into an existing pack in the initial release.
- `examples <name>` and `templates <name>`
  - treat the command namespace as the pack root selector,
  - support the same render flags and output semantics as `render`,
  - are defined only when the target pack has exactly one root-level `*.j2`
    file.
- `reports init`
  - creates the shared reports scaffold and starter catalog,
  - does not own repo-specific producer command bodies.
- `reports smoke`
  - accepts the smoke fixture and vars inputs,
  - runs the shared smoke render path,
  - emits the smoke latest-artifact set without owning repo-specific smoke
    logic beyond the shared harness contract.
- `reports finalize`
  - accepts one producer-owned latest artifact set,
  - writes the canonical `report.json` sidecar,
  - optionally copies the artifact set into the timestamped archive tree.
- `reports render-spec`
  - accepts one TOML semantic spec file,
  - renders Mermaid from `state_machine` and `sql_query` specs,
  - writes one latest artifact plus sidecar using the shared report output
    contract.
- `reports index`
  - summarizes deterministic latest entrypoints and report metadata from the
  catalog.
- `reports verify`
  - checks required report artifacts for presence and reports missing evidence
    as a failure.
- `reports publish-manifest`
  - writes `reports/latest/publish-manifest.json`,
  - derives manifest content from current latest sidecars and artifact sets,
  - skips optional reports whose latest artifact sets are absent,
  - fails when required report evidence is missing,
  - lists intended publish destinations without owning upload behavior.
- `help`
  - with no topic and no `--list`, prints a human-readable topic index,
  - `--list` prints a UTF-8, newline-delimited topic name per line in registry
    order, with no labels or indentation, as the stable shell-pipeline form,
  - `--json` uses the versioned `DiagnosticEnvelope`; the index/list payload is
    `{ "topics": ["..."] }`, and a topic payload is
    `{ "topic": "...", "manual": "..." }`,
  - a valid topic prints that topic's bundled manual content verbatim,
  - an unknown topic fails closed with exit `3` and lists valid topic names,
  - has no rendering side effects and does not go through `compose`,
  - is an explicit CLI command: clap's automatic `help` subcommand is disabled
    while the generated `--help` flag remains enabled,
  - resolves topic names only after the `help` command has been selected, so a
    topic may equal a real root command (`help render` versus `render`) without
    shadowing or reinterpreting that root command.
- The generated root `sc-compose --help` output must retain a final
  discoverability footer directing users to `sc-compose help` (and
  `sc-compose help <topic>`) for the complete bundled manual index. This is a
  CLI parser/help-rendering concern, not a `sc-composer` library concern.

Guidance and prompt input model:

- `--guidance <text>` and `--guidance-file <path|->` feed `guidance_block`.
- `--prompt <text>` and `--prompt-file <path|->` feed `user_prompt`.
- The CLI rejects ambiguous attempts to read both blocks from the same stdin
  stream in one invocation.

CLI alias model:

- `--agent-type` is a CLI alias for `--agent`.
- `--ai` is a CLI alias for `--runtime`.
- Aliases are normalized in the CLI before constructing `ComposeRequest`.

### 13.1 Command Output Schemas

The CLI owns final output shaping. Library result types may be richer than the
command-facing JSON contract.

All `--json` command output uses the versioned `DiagnosticEnvelope` transport:

```json
{
  "schema_version": "1",
  "payload": {},
  "diagnostics": []
}
```

`help --list --json` and `help --json` use this payload shape:

```json
{
  "topics": ["exit-codes", "render"]
}
```

`help <topic> --json` uses this payload shape:

```json
{
  "topic": "render",
  "manual": "# sc-compose render\n..."
}
```

The non-JSON `help --list` schema is intentionally line-oriented for shell
pipelines: UTF-8 topic names, one per line, in registry order, with no labels
or indentation. The JSON form is the machine-readable alternative and carries
the same ordered topic data inside the envelope.

The schemas below define the `payload` shape for each command.

`render --json`

```json
{
  "output_path": "stdout",
  "bytes_written": 123,
  "template": "path/to/template.md.j2",
  "body": "rendered document text"
}
```

For non-dry-run stdout renders, `body` contains the rendered document. When
`--output <file>` is supplied, `body` is omitted because the file is the
source of truth.

`render --dry-run --json`

```json
{
  "would_write": ".prompts/example-01HXYZ.md",
  "would_change": true,
  "template": "path/to/template.md.j2",
  "rendered_preview": "preview text"
}
```

`resolve --json`

```json
{
  "resolved_path": ".claude/agents/example.md.j2",
  "search_trace": [
    ".claude/agents/example.md.j2",
    ".agents/agents/example.md.j2"
  ],
  "found": true
}
```

`template-init --json`

```json
{
  "template_path": "path/to/template.md",
  "template_added": true,
  "would_change": true,
  "vars": ["task"]
}
```

`validate --json`

```json
{
  "valid": false
}
```

`init --json`

```json
{
  "workspace_root": "/repo",
  "created_files": [
    ".prompts/",
    ".gitignore"
  ]
}
```

`init --dry-run --json`

```json
{
  "action": "init",
  "would_affect": [
    ".prompts/",
    ".gitignore"
  ],
  "changed": false,
  "would_change": true,
  "skipped": false
}
```

`examples list --json` (bare `examples` with no pack name lists the same
packs and exits 0)

```json
{
  "packs": [
    {
      "name": "changelog-categories",
      "path": "/path/to/share/sc-compose/examples/changelog-categories.md.j2",
      "required_variables": ["categories", "date", "version"],
      "sample_vars": "/path/to/share/sc-compose/examples/changelog-categories.sample-vars.json"
    }
  ]
}
```

`required_variables` lists the inputs the pack's frontmatter declares as
required, or is `null` when the pack declares no variable schema or its
frontmatter does not parse (the pack is still listed);
`sample_vars` is the adjacent `<name>.sample-vars.json` path, usable
with `--var-file`, or `null` when the pack ships none. An unknown pack name
fails with `ERR_CONFIG_PACK_NOT_FOUND`, and the message suggests the nearest
discovered pack name when one is close (for example
``example pack `hellp` was not found; did you mean `hello`?``).

`templates list --json`

```json
{
  "packs": [
    {
      "name": "hello",
      "path": "/path/to/templates/hello"
    }
  ]
}
```

`templates add --json`

```json
{
  "name": "pytest-fixture",
  "source": "/path/from",
  "destination": "/path/to",
  "changed": true
}
```

Named render through `examples <name>` and `templates <name>` reuses the
`render` and `render --dry-run` payload schemas.

`observability-health --json`

```json
{
  "logging": {
    "state": "Healthy",
    "dropped_events_total": 0,
    "flush_errors_total": 0,
    "active_log_path": "<log_root>/logs/sc-compose.log.jsonl",
    "sink_statuses": [],
    "last_error": null,
    "query": null
  }
}
```

`frontmatter-init --json`

```json
{
  "template_path": "templates/example.md.j2",
  "frontmatter_added": true,
  "would_change": true,
  "vars": [
    "name",
    "role"
  ]
}
```

Non-render `--dry-run --json`

```json
{
  "action": "frontmatter-init",
  "would_affect": [
    "templates/example.md.j2"
  ],
  "changed": false,
  "would_change": true,
  "vars": [
    "name",
    "role"
  ],
  "skipped": false
}
```

Schema notes:

- `search_trace` is the CLI serialization of the library resolver search path
  trace.
- `location` is a single string field in CLI JSON even when the library tracks
  path, line, and column separately.
- `rendered_preview` is the dry-run preview string.
- `payload.logging.query` is `null` when query/follow health is unavailable and
  otherwise contains a `QueryHealthReport`.
- `active_log_path` is derived from the configured log root and service name
  using the `LOG-008` layout `<log_root>/logs/<service>.log.jsonl`.
- The concrete path is platform-dependent; on Windows it may be drive-qualified.

### 13.2 JSON Template Contract Lint

`validate --lint` and the source scanner lives in `crates/sc-composer/src/template_scanner.rs`.
The scanner expands includes through `sc-composer`, classifies JSON templates
using the shared suffix helper, and reports source paths, include chains,
line/column locations, effective mode, and canonical diagnostics. The
`sc-compose lint` command and its repository
`template-contracts` target are RETIRED (Rand ruling 2026-12-13: "We don't
add sc-lint to product."). Static source findings never claim that an unrendered dynamic
branch has been proven safe.

`just lint` runs the installed `sc-lint` tool directly through `.sc-lint/` and
its target TOMLs; sc-compose has no runner or integration code for it. A
missing root, unreadable template, or include failure under `validate --lint`
is reported as a failure rather than a green pass.

## CLI feature ownership

Each CLI feature is owned by one library module and reachable from the wheel
through the same call (FR-31). Crates:

- `sc-composer`, `sc-composer-beads`, `sc-compose-config` (ADR-0027): existing
  or ADR-recorded.
- `sc-compose-packs`: production library for template/example pack discovery,
  storage, metadata and `templates add`. **Pending Rand** (default choice; the
  alternative is module `sc-composer::packs`). Edges: packs -> `sc-composer`
  (`VariableName`, `InputValue` for `TemplatePack::input_defaults`), packs ->
  `sc-compose-config` (`templates_dir`, `data_dir`). No edge to `sc-compose`.
- `sc-compose-reports`: production crate (Rand 2026-12-13 15:10: 'reports are part of product they stay.') for reports
  only; the sc-lint runner and template-contracts target are retired (Rand
  ruling, 2026-12-13). Edge: reports ->
  `sc-composer` (analyzer). Edges `sc-compose` -> reports and
  `bindings/python` -> reports (FR-31).

Boundary files for these crates live in `boundaries/<crate>/`
(`sc-compose-packs/template-packs.toml`, `sc-compose-reports/reports.toml`,
`sc-compose-config/config-adapter.toml`, state `planned`). The CLI, wheel and
beads-wheel boundary files list the allowed edges above. Devs do not edit
`CLAUDE.md` or `boundaries/`.

All new wheel functions live in `bindings/python/src/functions.rs` (module
`sc_compose`) except beads functions in `bindings/sc-composer-beads-python/src/lib.rs`
(module `sc_composer_beads`). Style follows the existing code: `#[pyfunction]`
with `#[pyo3(signature = (...))]`, keyword-only options after `*`, paths via
`coerce_path_like`, errors via `compose_error_to_pyerr` / the beads error
family. Library function names below are targets the library beads define.

| PT | CLI command / flag | Owning crate::module | Wheel module | Python function and signature | Library function called |
| --- | --- | --- | --- | --- | --- |
| PT-001 | render (basic) | `sc-composer::composer` | `sc_compose` | existing `compose(request)`, `compose_file(request)` | `sc_composer::compose` |
| PT-002 | render `--variable-delimiters` | `sc-composer::renderer` | `sc_compose` | existing `discover_tokens_with_brace_count(text, brace_count)`, `render_all` | `sc_composer::render_all` |
| PT-003 | render `--output` / `--dry-run` | `sc-composer::composer` | `sc_compose` | to add `write_composed(result: ComposeResult, *, output: str \| PathLike \| None = None, dry_run: bool = False, append: bool = False) -> WriteResult` | `sc_composer::write_composed` |
| PT-004 | render `--append` | `sc-composer::composer` | `sc_compose` | same `write_composed(..., append=True)` | `sc_composer::write_composed` |
| PT-005 | render `--guidance` / `--prompt` | `sc-composer::composer` | `sc_compose` | existing `compose(request)`; the wheel's `ComposeRequest` exposes `guidance_block` and `user_prompt` | `sc_composer::compose` (request fields) |
| PT-006 | render `--var` / `--env-prefix` | `sc-composer::variables` | `sc_compose` | to add `collect_variables(*, var: Sequence[str] = (), env_prefix: str \| None = None, env: Mapping[str, str] \| None = None) -> dict[str, InputValue]` | `sc_composer::collect_variables` |
| PT-007 | render `--var-file` | `sc-composer::var_file` | `sc_compose` | to add `load_var_file(path: str \| PathLike) -> dict[str, InputValue]` | `sc_composer::load_var_file` |
| PT-008 | render `--pass` / `--all` | `sc-composer::renderer`, `sc-composer::composer` | `sc_compose` | existing `render_all`; to add `compose_multi_pass(request: ComposeRequest, *, passes: Sequence[Mapping[str, InputValue]] = ()) -> ComposeResult` (the CLI `--all` contract: expansion, pass-count refusal, single-pass fallback warning) | `sc_composer::render_all`, `sc_composer::compose_multi_pass` |
| PT-009 | resolve | `sc-composer::resolver` | `sc_compose` | existing `resolve_profile`, `resolve_template_path` | `sc_composer::resolve_profile` |
| PT-010 | validate (`--check-render`, `--lint`) | `sc-composer::validate` | `sc_compose` | existing `validate(request)`; to add keyword `check_render: bool = False` (the CLI `--check-render` path) | `sc_composer::validate`, `sc_composer::checked_validate` |
| PT-031 | lint `[<template>...]` (FR-8b) | `sc-composer` analyzer (Z1.3); repo sweep stays where it is | `sc_compose` | to add `lint_templates(templates: Sequence[str \| PathLike] = (), *, root: str \| PathLike = ".") -> LintReport` | existing analyzer / `lint_repository_templates` (moved to the library with Z1.3) |
| PT-011 | RETIRED (Rand ruling 2026-12-13): lint `--target template-contracts` | `sc-compose-reports::template_contracts` | `sc_compose` | to add `lint_template_contracts(root: str \| PathLike, *, templates: Sequence[str] = ()) -> LintReport` | `sc_compose_reports::lint_template_contracts` |
| PT-012 | RETIRED (Rand ruling 2026-12-13): lint (sc-lint runner) | `sc-compose-reports::sc_lint` | `sc_compose` | to add `run_sc_lint(root: str \| PathLike, *, target: str \| None = None, config: str \| PathLike \| None = None) -> LintReport` | `sc_compose_reports::run_sc_lint` |
| PT-013 | verify (`--against`, `--builtin-var`) | `sc-composer::verify` | `sc_compose` | existing `verify(...)` | `sc_composer::verify` |
| PT-014 | extract | `sc-composer::extract` | `sc_compose` | existing `extract_variables(template, rendered, *, format="xml", include=None, exclude=None)` | `sc_composer::extract_variables` |
| PT-015 | template-init | `sc-composer::template_init` | `sc_compose` | to add `template_init(path: str \| PathLike, passes: Sequence[TemplateInitPass], *, force: bool = False, dry_run: bool = False) -> FrontmatterInitResult` | `sc_composer::template_init` |
| PT-016 | frontmatter-init | `sc-composer::frontmatter_init` | `sc_compose` | existing `frontmatter_init(path, force=False, dry_run=False)` | `sc_composer::frontmatter_init` |
| PT-017 | init | `sc-composer::init_workspace` | `sc_compose` | existing `init_workspace(root, dry_run=False)` | `sc_composer::init_workspace` |
| PT-018 | examples | `sc-compose-packs::store` | `sc_compose` | to add `list_examples(*, data_dir: str \| PathLike \| None = None) -> list[Example]` (the fields `load_examples` returns), `get_example(name: str, *, data_dir: str \| PathLike \| None = None) -> TemplatePack \| None`, `suggest_example(name: str, *, data_dir: str \| PathLike \| None = None) -> str \| None` (the CLI not-found suggestion) | `sc_compose_packs::TemplateStore::list`, `get_example`, `sc_compose_packs::suggest` |
| PT-019 | templates list | `sc-compose-packs::store` | `sc_compose` | to add `list_templates(*, templates_dir: str \| PathLike \| None = None) -> list[TemplateMeta]` | `sc_compose_packs::TemplateStore::list` |
| PT-020 | templates add | `sc-compose-packs::store` | `sc_compose` | to add `add_template(source: str \| PathLike, *, name: str \| None = None, templates_dir: str \| PathLike \| None = None) -> TemplateAddResult` | `sc_compose_packs::TemplateStore::add` |
| PT-021 | reports init | `sc-compose-reports::reports` | `sc_compose` | to add `reports_init(root: str \| PathLike) -> ReportsInitResult` | `sc_compose_reports::reports_init` |
| PT-022 | reports smoke | `sc-compose-reports::reports` | `sc_compose` | to add `reports_smoke(root: str \| PathLike, *, fixture: str \| PathLike, vars: str \| PathLike, archive: bool = False) -> ReportsSmokeResult` | `sc_compose_reports::reports_smoke` |
| PT-023 | reports index | `sc-compose-reports::reports` | `sc_compose` | to add `reports_index(root: str \| PathLike) -> ReportIndex` | `sc_compose_reports::reports_index` |
| PT-024 | reports verify | `sc-compose-reports::reports` | `sc_compose` | to add `reports_verify(root: str \| PathLike) -> ReportVerifyResult` | `sc_compose_reports::reports_verify` |
| PT-025 | report-render-many | `sc-compose-reports::reports` | `sc_compose` | to add `report_render_many(root: str \| PathLike, *, id: str, glob: str, output_dir: str \| PathLike, template: str \| None = None, family: str \| None = None) -> RenderManyResult` | `sc_compose_reports::report_render_many` |
| PT-026 | report-catalog | `sc-compose-reports::catalog` | `sc_compose` | to add `report_catalog(root: str \| PathLike) -> ReportCatalog` | `sc_compose_reports::report_catalog` |
| PT-032 | reports finalize | `sc-compose-reports::reports` | `sc_compose` | to add `reports_finalize(root: str \| PathLike, *, report_id: str, kind: str, status: str = "pass", entrypoint: str \| PathLike, artifacts: Sequence[str \| PathLike] = (), archive: bool = False) -> MaterializedReport` | `sc_compose_reports::reports_finalize` |
| PT-033 | reports render-spec | `sc-compose-reports::reports` | `sc_compose` | to add `reports_render_spec(root: str \| PathLike, *, spec_path: str \| PathLike, archive: bool = False) -> ReportsSmokeResult` | `sc_compose_reports::reports_render_spec` |
| PT-034 | reports publish-manifest | `sc-compose-reports::reports` | `sc_compose` | to add `reports_publish_manifest(root: str \| PathLike) -> PublishManifestResult` | `sc_compose_reports::reports_publish_manifest` |
| PT-027 | bead render / validate / preview-pour / pour / preview-attach / attach | `sc-composer-beads` | `sc_composer_beads` | existing `render`, `validate`, `preview_pour`, `pour`, `preview_attach`, `attach` | `sc_composer_beads::execute_bead_request_with_options` |
| PT-028 | bead repour | `sc-composer-beads` | `sc_composer_beads` | existing `repour`, `preview_repour` | `sc_composer_beads::execute_bead_request_with_options` |
| PT-029 | bead pour `<formula>` direct form | `sc-composer-beads` | `sc_composer_beads` | to add `pour_formula(formula: str \| PathLike, *, variables: Mapping[str, str] \| None = None, root: str \| PathLike \| None = None, dry_run: bool = False, render_by: str \| None = None, strict: bool = False, allow_uncommitted: bool = False) -> BeadComposeReceipt` (CLI direct-form options) | `sc_composer_beads::run_direct_pour(DirectPourInput) -> DirectPourOutcome` (Python `pour_formula` maps onto it) |
| PT-030 | config file allowed roots (all commands) | `sc-compose-config` | `sc_compose`, `sc_composer_beads` | to add `load_allowed_roots(start: str \| PathLike) -> EffectiveRoots` in both modules | `sc_compose_config::load` (Python projects `Settings.allowed_roots` and warnings) |
| none | help / reference | `sc-compose` (CLI-only) | none | CLI-only | none |
| none | observability-health | `sc-compose` (CLI-only) | none | CLI-only | none |

Each PT id names one parity test that runs the CLI and the wheel function on
the same input and compares the contract fields (not message wording).

Rows to add, grouped by library bead, with wheel line estimates (about 15-30
lines per `#[pyfunction]` including signature and error mapping, plus about 15
lines per new result wrapper class):

| Library | Rows | Functions | Estimate |
| --- | --- | --- | --- |
| composer | PT-003, 004, 005, 006, 007, 015 | `write_composed`, `compose_with_guidance`, `collect_variables`, `load_var_file`, `template_init` (5 x 25) + `WriteResult`, `TemplateInitResult` (30) | ~155 |
| beads | PT-029, PT-030 (beads) | `pour_formula` (30), `load_allowed_roots` (25) | ~55 |
| packs | PT-018, 019, 020 | `list_examples`, `get_example`, `list_templates`, `add_template` (4 x 25) + `TemplateMeta`, `TemplatePack`, `TemplateAddResult` (45) | ~145 |
| reports | PT-021-026, PT-032-034 (PT-011, PT-012 retired) | `reports_init`, `reports_smoke`, `reports_index`, `reports_verify`, `report_render_many`, `report_catalog`, `reports_finalize`, `reports_render_spec`, `reports_publish_manifest` + each operation's own result class | ~245 |
| config | PT-030 (sc_compose) | `load_allowed_roots` (25) + `EffectiveRoots` (15) | ~40 |

Total about 640 wheel lines; the pending-Rand reports edge removes the reports
group (about 245) if the answer is no, and FR-31 is then met for reports by a
separate decision.

## 14. Output Path Policy (FR-7)

File-writing behavior should be centralized rather than duplicated per command.

Policy requirements:

- file mode strips the final `.j2` suffix,
- profile mode writes to `.prompts/<name>-<ulid>.md`,
- explicit `--output` overrides derived behavior,
- dry-run returns the same derived target information without writing files.

## 15. Template Pack Architecture (FR-1d, FR-2, FR-7)

Template packs are owned per [CLI feature ownership](#cli-feature-ownership). They do not change the core
`sc-composer` composition semantics.

Root resolution:

- bundled examples root:
  1. `SC_COMPOSE_DATA_DIR/examples`
  2. install-relative `../share/sc-compose/examples/`
- user templates root:
  1. `SC_COMPOSE_TEMPLATE_DIR`
  2. platform user-data directory joined with `sc-compose/templates/`

Layout rules:

- examples are flat `*.j2` files stored directly under the bundled examples
  root,
- example names are derived from the filename by removing the trailing `.j2`
  suffix and then one remaining source extension when present,
- normalized example names must remain unique after that derivation step,
- templates are one subdirectory per template under the user templates root,
- template names are directory names,
- template directories may contain one or more files,
- template directories may contain non-template assets retained verbatim when a
  directory source is imported with `templates add`,
- template directories may contain an optional `template.json`.

`TemplateStore`

- `TemplateStore` is owned by `sc-compose-packs` (see
  [CLI feature ownership](#cli-feature-ownership)) and does not exist in
  `sc-composer` or the `sc-compose` CLI,
- it owns discovery, named lookup, and user-template import for one source
  root,
- `TemplateStore` stays the public facade. It is built from explicit resolved
  `PathBuf`s (examples root and templates root, which callers resolve from
  `sc-compose-config`), and the example/template split is internal; no public
  `StoreKind` (Z1.6, architect 2026-12-13),
- `TemplateMeta` carries:
  - `name: String`
  - `path: PathBuf`
  - `description: Option<String>`
  - `version: Option<String>`
- `TemplatePack` carries:
  - `root: PathBuf`
  - `template_path: PathBuf`
  - `input_defaults: Map<VariableName, InputValue>`
- `TemplateAddResult` carries:
  - `name: String`
  - `source: PathBuf`
  - `destination: PathBuf`
  - `changed: bool`
- required methods:
  - `list() -> Result<Vec<TemplateMeta>>`
  - `get_example(name: &str) -> Result<Option<TemplatePack>>`
  - `get_template(name: &str) -> Result<Option<TemplatePack>, PackError>`
  - `add(source: &Path, requested_name: Option<&str>) -> Result<TemplateAddResult, PackError>`
- examples and templates use the same abstraction with different layout rules:
  - examples list and named lookup operate on flat `*.j2` files,
  - templates list and named lookup operate on subdirectories and resolve the
    single root-level `*.j2` entry file when renderable,
  - `ERR_CONFIG_TEMPLATE_EXISTS` is the structured duplicate-import path,
  - `ERR_CONFIG_PACK_NOT_RENDERABLE` is raised for zero-or-many root-level
    `*.j2` files,
  - manifest parse failures use `ERR_CONFIG_PARSE`, and filesystem read
    failures use `ERR_IO`,
  - `PackError` is an alias of `sc_error::Error`.

Command extraction:

- `src/commands/examples.rs` owns `run_examples_list` and
  `run_examples_render`,
- `src/commands/templates.rs` owns `run_templates_list`, `run_templates_add`,
  and `run_templates_render`,
- `main.rs` retains the top-level CLI shape and dispatch only.

`template.json` is intentionally narrow and user-facing:

```json
{
  "description": "Minimal greeting example",
  "version": "1.0.0",
  "input_defaults": {
    "name": "world"
  }
}
```

Manifest rules:

- `description` is for list and help output,
- `version` is pack metadata only,
- `input_defaults` contributes pack-level default inputs,
- user-template input defaults merge with request inputs using the precedence
  defined in the requirements:
  1. explicit input variables
  2. environment-derived variables
  3. `template.json` `input_defaults`
  4. frontmatter defaults
- `input_defaults` values use the same `InputValue` contract as other caller
  inputs:
  - scalars,
  - objects with string keys,
  - arrays of scalars,
  - empty arrays are valid,
  - arrays of objects are valid when the array is the variable value itself,
  - recursive arrays and objects are accepted at any finite depth
- Recursive structured-input behavior is governed by
  [ADR-E1](#61-adr-e1-recursive-structured-input-contract-2026-07-29); no
  separate template-pack restriction applies.
- no manifest field selects entrypoints, paths, hooks, or alternate execution
  behavior in the initial release.

Implicit named render convention:

- `examples <name>` resolves the flat example file with matching stem,
- `templates <name>` resolves the single root-level `*.j2` file in the named
  template directory,
- if a template directory contains zero or multiple root-level `*.j2` files,
  it remains listable but is not implicitly renderable by name,
- supporting assets remain available for directory-import workflows and future
  expansion, but they do not change the initial render resolution rules.

## 15a. Report Artifact Contract (Implemented In Sprint B1)

Sprint B1 implements reporting as a generic artifact contract. This section
is now active runtime behavior rather than a planning-only note.

Sprint B1 partial implementation scope:

- the report catalog loader and validator for `reports/catalog/reports.toml`
  and the initial `reports` CLI surface are owned by the library named in
  [CLI feature ownership](#cli-feature-ownership):
  - `reports init`
  - `reports smoke`
  - `reports index`
  - `reports verify`
- Sprint B1 does not yet implement shared repo scaffolding, latest/archive
  writers, or publish-manifest generation; later sprints close those
  follow-on runtime seams

Implemented filesystem contract:

- authored docs remain under `docs/`
- report sources and catalog inputs live outside `docs/` under paths such as:
  - `reports/catalog/`
  - `reports/specs/`
  - `reports/templates/`
- generated evidence lives outside `docs/` under paths such as:
  - `reports/latest/<report-id>/`
  - `reports/archive/<timestamp>/<report-id>/`
- each generated report carries a machine-readable metadata sidecar located
  with its generated output, for example
  `reports/latest/<report-id>/report.json`

Implemented catalog contract:

```toml
[[report]]
id = "sc-lint"
kind = "lint"
producer = "just lint"
required = true
entrypoint = "reports/latest/sc-lint/index.html"
metadata = "reports/latest/sc-lint/report.json"
```

The canonical report catalog field inventory, requiredness rule, and shared
reporting boundary rule are defined in `docs/requirements.md` under
`### Report Artifact Contract (Implemented In Sprint B1)`.

Ownership split:

- producer recipes own domain data gathering and report generation
- `sc-compose` owns rendering semantics where it is selected as the renderer
- consumer repos own domain-specific source inputs, producer entrypoints, and
  publish surfaces

Boundary rules:

- network publish behavior remains outside `sc-composer` and `sc-compose`
- browser-open behavior remains outside `sc-composer` and `sc-compose`
- A1 only locks the shared artifact and catalog shape
- the canonical latest/archive output policy is defined in
  `docs/requirements.md` under `### Phase A Latest/Archive Output And Reports
  Aggregator Contract (Implemented In Sprint B5)`
- the canonical publish-manifest contract is defined in `docs/requirements.md`
  under `### Publish-Manifest And CI Handoff Contract`
- later sprints may extend those contracts with implementation-specific
  publish workflow details

## 15b. Source-Driven Rendering Contract (Implemented In Sprint B3)

The canonical source-driven rendering contract, including collection-discovery
ownership and generated-manifest semantics, is defined in `docs/requirements.md`
under `### Source-Driven Rendering Contract (Implemented In Sprint B3)`. This
architecture section keeps only the illustrative extracted input shape for that
contract and does not restate the normative prose.

Planned extracted input shape per discovered source:

```json
{
  "source_path": "docs/atm/diagrams/atm-list.mmd",
  "output_path": "reports/latest/state-diagrams/panels/atm-list.xhtml",
  "stem": "atm-list",
  "meta": {
    "title": "`atm list`",
    "sets": ["cli", "query"]
  }
}
```

## 15c. Latest/Archive Policy And Reports Aggregator (Implemented In Sprint B5)

The canonical latest/archive output policy is defined in
`docs/requirements.md` under `### Latest/Archive Output And Reports
Aggregator Contract (Implemented In Sprint B5)`. This architecture section keeps only the
illustrative output shape for that contract and does not restate the normative
policy prose.

Illustrative output shape:

```json
{
  "latest": "reports/latest/sc-lint/index.html",
  "archive": "reports/archive/2026-05-25T22-10-00Z/sc-lint/index.html",
  "metadata": "reports/latest/sc-lint/report.json"
}
```

## 15d. Publish Manifest And CI Handoff

The canonical publish-manifest contract is defined in
`docs/requirements.md` under `### Publish-Manifest And CI Handoff Contract`.
This architecture section keeps only the
illustrative manifest shape for that contract and does not restate the
normative ownership or boundary prose.

Illustrative publish-manifest shape:

```json
{
  "generated_at": "2026-05-25T22:10:00Z",
  "reports": [
    {
      "report_id": "state-diagrams",
      "kind": "diagram",
      "entrypoint": "reports/latest/state-diagrams/index.html",
      "archive_root": "reports/archive/2026-05-25T22-10-00Z/state-diagrams",
      "files": [
        {
          "role": "entrypoint",
          "path": "reports/latest/state-diagrams/index.html",
          "publish_to": "reports/state-diagrams/index.html"
        },
        {
          "role": "metadata",
          "path": "reports/latest/state-diagrams/report.json",
          "publish_to": "reports/state-diagrams/report.json"
        }
      ]
    }
  ]
}
```

## 15e. Producer Recipes And Aggregator Surface (Implemented In Sprint B2)

The canonical producer-command surface and `just reports` contract are defined
in `docs/requirements.md` under `### Producer Recipe Contract (Implemented In
Sprint B2)`. This architecture section intentionally defers to that
requirements section rather than restating the command block or aggregator
contract prose.

Adding repo-specific producer commands must not require changing the shared
aggregation or discovery contract.

## 15f. Semantic Report-Spec Contract

The canonical semantic report-spec contract is defined in
`docs/requirements.md` under `### Semantic Report-Spec Contract`. That
requirements section is the normative owner for the
`state_machine` / `sql_query` field inventory, the transitional Mermaid rule,
the semantic QA direction, and the extension rule. This architecture section
intentionally defers to that requirements section rather than restating those
lists or transition-policy details.

Runtime integration notes:

- semantic spec source files are TOML
- `reports render-spec` emits Mermaid latest outputs and shared sidecars
- `report-render-many` may discover TOML semantic specs and render shared
  diagram-family outputs from them

## 15h. Implemented Cross-Use-Case Proof Families

This repo now carries one checked-in Phase B proof set under `reports/` plus
the reference `Justfile` producer surface.

Runtime proof direction:

- lint/test/smoke producers remain repo-local commands (sc-lint itself is an installed tool, not product code) while using the shared
  artifact, sidecar, archive, verification, and publish-manifest runtime
- state-machine and SQL-query diagrams render through the same shared model
  without inventing a diagram-only publication contract
- `report-evidence-summary` is the new bundled Phase B proof vehicle
- `sprint-report-html` remains the backward-compatible bundled example covered
  by the shared proof harness
## 15g. Follow-On Template Families And Shared Panel Chrome (Implemented In Sprint B4)

Sprint B4 implements shared template-family selection and shared panel chrome
so consumer repos reuse one UI contract instead of rebuilding it per report
family.

Initial template families:

- lint/test/smoke evidence reports
- public API, CLI, and ICD style reports
- diagram, state-machine, and SQL-query reports

For the canonical selection and override example, see
`docs/phase-A/sprint-A5.md`.

The authoritative override contract, bundled shared template root, consumer
activation config, shared panel contract, ownership split, Jinja2 block
boundary, required template variables, and include deferral are defined in
`docs/phase-A/sprint-A5.md`.

## 16. `init` Command Behavior (FR-7)

`init_workspace` and the CLI `init` command must:

- create `.prompts/` if needed,
- ensure `.prompts/` is ignored by Git,
- scan repository templates,
- validate discovered templates,
- return recommendations for missing or weak frontmatter,
- fail when invalid templates are found.

This keeps the repository bootstrap step useful as an early correctness check,
not just as directory creation.

Variable-file behavior:

- `--var-file` loads a JSON or YAML object,
- keys are strings,
- values are `InputValue`,
- object values with string keys are valid,
- sequence values may contain recursive JSON/YAML-compatible values at any
  finite depth.

## 17. Safety Model (FR-4)

- Default deny for out-of-root file access
- No shell execution inside the composition pipeline
- No evaluation of arbitrary host code from templates
- No hook execution from template packs or `template.json`
- Include stack tracked for all include-related diagnostics
- Deterministic failure semantics for path escape, missing include, cycle, and
  depth overflow

Follow-on boundary note:

- Browser-open/post-render behavior for HTML report workflows remains outside
  `sc-compose` itself and belongs in wrapper tooling such as the
  `/sprint-report` skill.
- The follow-on HTML report plan intentionally separates structured-input
  support in `sc-compose` from workflow orchestration around multiple render
  calls.

## 18. Error and Exit Semantics (FR-7, FR-8)

The library should expose typed errors with stable categories. Validation
results should remain structured and not collapse into string-only errors.

Exit codes: FR-7b.

### 18.1 Failure Mode Matrix

Canonical failures must map to stable error classes and stable codes.

| Failure condition | Class | Stable code |
| --- | --- | --- |
| Template not found | `RESOLVE` | `ERR_RESOLVE_NOT_FOUND` |
| Template path outside the allowed roots (ADR-0026 D1; implemented on the Phase V candidate at `f3d523e0`, integration pending) | `RESOLVE` | `ERR_RESOLVE_ESCAPE` |
| Ambiguous template match | `RESOLVE` | `ERR_RESOLVE_AMBIGUOUS` |
| Include target not found | `INCLUDE` | `ERR_INCLUDE_NOT_FOUND` |
| Include path or its resolved target (including a dangling symlink target) escapes confinement root | `INCLUDE` | `ERR_INCLUDE_ESCAPE` |
| Include cycle detected | `INCLUDE` | `ERR_INCLUDE_CYCLE` |
| Include depth exceeds limit | `INCLUDE` | `ERR_INCLUDE_DEPTH` |
| Include target cannot be exhaustively enumerated as a static dependency | `INCLUDE` | `ERR_INCLUDE_DYNAMIC_UNRESOLVED` |
| Duplicate frontmatter variable | `VALIDATION` | `ERR_VAL_DUPLICATE` |
| Empty template body | `VALIDATION` | `ERR_VAL_EMPTY` |
| Root template has no frontmatter block | `VALIDATION` | `ERR_VAL_MISSING_FRONTMATTER` |
| Required variable not satisfied after context merge | `VALIDATION` | `ERR_VAL_MISSING_REQUIRED` |
| Undeclared referenced token in strict validation or render mode | `VALIDATION` | `ERR_VAL_UNDECLARED_TOKEN` |
| Extra provided variable when policy is `error` | `VALIDATION` | `ERR_VAL_EXTRA_INPUT` |
| Referenced variable has no merged runtime binding when the unbound-variable policy is `error` | `VALIDATION` | `ERR_VAL_UNBOUND_VARIABLE` |
| Stdin read attempted twice | `RENDER` | `ERR_RENDER_STDIN_DOUBLE_READ` |
| Output write failure | `RENDER` | `ERR_RENDER_WRITE` |
| Template syntax or engine evaluation error (ADR-0026 D2; implemented on the Phase V candidate at `f3d523e0`, integration pending) | `RENDER` | `ERR_RENDER_TEMPLATE` |
| Template called `raise_exception(msg)` (message verbatim, calling file and line) | `RENDER` | `ERR_RENDER_RAISED` |
| JSON Lines append rendered a non-object value | `RENDER` | `ERR_RENDER_APPEND_NOT_OBJECT` |
| JSON Lines append target has no final newline | `RENDER` | `ERR_RENDER_APPEND_NO_FINAL_NEWLINE` |
| Frontmatter rewrite refused on read-only target | `CONFIG` | `ERR_CONFIG_READONLY` |
| Command line is invalid, or a command is invoked in an incompatible mode | `USAGE` | `ERR_USAGE` |
| Argument has the wrong type or value | `ARGUMENT` | `ERR_ARGUMENT` |
| I/O operation failed (`details.path` names the path) | `IO` | `ERR_IO` |
| Bug in the tool, including a panic caught at an adapter boundary | `INTERNAL` | `ERR_INTERNAL` |
| Text/config file exists but is not readable as valid text | `CONFIG` | `ERR_CONFIG_READ` |
| Config file missing or malformed | `CONFIG` | `ERR_CONFIG_PARSE` |
| Invalid var-file shape or unsupported YAML merge key (with source location and explicit-mapping recovery) | `CONFIG` | `ERR_CONFIG_VARFILE` |
| Malformed object from structured input source | `VALIDATION` | `ERR_VAL_OBJECT_SHAPE` |
| Nested required path expects an object but receives a scalar, or vice versa | `VALIDATION` | `ERR_VAL_SHAPE_MISMATCH` |
| Nested required field absent inside a present object or array member | `VALIDATION` | `ERR_VAL_MISSING_NESTED_FIELD` |
| Example or template pack name not found | `CONFIG` | `ERR_CONFIG_PACK_NOT_FOUND` |
| Help topic name is not registered | `CONFIG` | `ERR_CONFIG_HELP_TOPIC_NOT_FOUND` |
| Named pack is not renderable because a bundled example name is ambiguous or a template pack has zero or multiple root-level `*.j2` files | `CONFIG` | `ERR_CONFIG_PACK_NOT_RENDERABLE` |
| `templates add` target name already exists | `CONFIG` | `ERR_CONFIG_TEMPLATE_EXISTS` |
| Python Beads adapter cannot serialize a value it returns to its caller (receipt, graph or relations); stage `output`; an adapter-level code | `ADAPTER` (`sc_composer_beads::codes::BEADS_OUTPUT_SERIALIZATION_FAILED`) | `BEADS_OUTPUT_SERIALIZATION_FAILED` |

## 19. Observability Integration (FR-9, FR-10, FR-11)

Architecture rules:

- `sc-composer` emits composition telemetry through its local
  `sc_composer::observer` hook layer.
- `sc-compose` provides the canonical concrete binding to the full
  `sc-observability` `Logger`.
- The initial release scope is logging-only:
  - structured log events
  - logger health reporting
  - graceful shutdown
  - downstream extension through the local observer hook model
- If no observer is provided, library and CLI behavior degrade to a no-op
  observability path rather than failing.
- Library observability hooks must remain usable by embedded consumers.
- Default sink paths for standalone CLI behavior must be tool-scoped.
- Observer and sink traits must be object-safe and `dyn`-compatible.
- Observer and sink adapters are intentionally public and unsealed so embedded
  hosts can
  provide their own implementations.
- `sc-observe` and `sc-observability-otlp` are not part of this initial
  release architecture.
- The current CLI uplift targets `sc-observability` `1.5.0` directly and does
  not add the `sc-observe` facade because `sc-compose` still owns concrete
  logger construction and sink registration at this seam.

Both observability dependencies are pinned to crates.io `=1.5.0` with
`default-features = false`; the CLI uses `sc_observability::v2::Logger` and
`sc_observability::v2::LogSink` with `SinkRegistration::typed(...)`. Both
`Logger::builder(...)` and `.build()` failures map to `CommandError::usage`
(exit 3), including the configured log root in the error context. Health querying
remains infallible and JSON serialization retains its fallback (ADR-0001).

### 19.1 Dependency Graph

The observability dependency chain is intentionally split so the library stays
runtime-agnostic:

```text
sc-compose -----> sc-composer
     |
     v
sc-observability -----> sc-observability-types
```

- `sc-composer` defines its own `CompositionObserver` hook trait and event
  types locally.
- `sc-observability` depends on `sc-observability-types` and owns `Logger`,
  `LogSink`, file sinks, console sinks, `LoggingHealthReport`,
  `QueryHealthReport`, and `QueryHealthState` through its public re-export
  surface.
- `sc-compose` depends on both `sc-composer` and `sc-observability`.
- The v2 logger uses shared-reference shutdown rather than logger typestates.
  The CLI observer tracks its own running/stopped state and retains the logger
  for post-shutdown health inspection; shutdown failures remain in health.
- The CLI observer adapter now routes direct lifecycle logging through
  `Logger::log(...)`; `Logger::emit(...)` remains only as an upstream
  compatibility path and is not the primary `sc-compose` call surface.

### 19.2 Library Injection Pattern

`sc-composer` exposes a caller-provided observer injection path through its
local `observer` module:

```rust
use sc_composer::observer::CompositionObserver;

pub trait CompositionObserver {
    fn on_pass_start(&mut self, event: &PassStartEvent) {}
    fn on_pass_end(&mut self, event: &PassEndEvent) {}
    fn on_verify_start(&mut self, event: &VerifyStartEvent) {}
    fn on_verify_end(&mut self, event: &VerifyEndEvent) {}
    fn on_resolve_attempt(&mut self, event: &ResolveAttemptEvent) {}
    fn on_resolve_outcome(&mut self, event: &ResolveOutcomeEvent) {}
    fn on_include_outcome(&mut self, event: &IncludeOutcomeEvent) {}
    fn on_validation_outcome(&mut self, event: &ValidationOutcomeEvent) {}
    fn on_render_outcome(&mut self, event: &RenderOutcomeEvent) {}
}

pub fn compose(request: &ComposeRequest) -> Result<ComposeResult, ComposeError>;
pub fn compose_with_observer(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
) -> Result<ComposeResult, ComposeError>;
```

Required library behavior:

- `Renderer::new()` remains observer-free, and `compose()` installs the built-in
  no-op observer unless a caller supplies an explicit observer.
- `compose_with_observer(...)` is the public end-to-end observability
  injection entry point.
- `CompositionObserver` is the local extension point for embedded hosts that
  do not opt into the CLI. Composition code emits through its typed callbacks.
  The library defines no single-event sink trait and no event enum; no host
  needs one (phase aa, arch-comp ruling 2026-12-19).
- The approved minimum library-owned callback set is:
  - `on_pass_start`
  - `on_pass_end`
  - `on_verify_start`
  - `on_verify_end`
  - `on_resolve_attempt`
  - `on_resolve_outcome`
  - `on_include_outcome`
  - `on_validation_outcome`
  - `on_render_outcome`
- The observer surface remains object-safe and callable through
  `&mut dyn CompositionObserver`.
- Command lifecycle events remain CLI-owned and must not be defined in
  `sc-composer`.

### 19.3 CLI Wiring

`sc-compose` constructs `sc-observability::v2::Logger` during CLI startup, wraps it
in a CLI-owned adapter that implements `sc_composer::observer::CompositionObserver`,
then passes that adapter into
`compose_with_observer(...)`.

CLI wiring rules:

- normal terminal execution enables both file and console sinks,
- `--json` execution disables the console sink so command stdout remains valid
  machine-readable output,
- command lifecycle logging remains CLI-owned and emits:
  - command start
  - command completion
  - command failure
- `observability-health` initializes the logger using the same configuration
  path as a normal CLI process, reads `Logger::health()`, prints a
  human-readable summary by default, and serializes the returned
  `LoggingHealthReport` under `--json`,
- `observability-health` reports process-local logger state only and does not
  depend on any daemon or background runtime,
- the same logger configuration keeps `RetainedLogPolicy::default()` enabled,
  so rotation, pruning, maintenance cadence, and shutdown join behavior stay
  owned by `sc-observability` rather than by wrapper code in `sc-compose`,
- `sc-observability` rotates log files by rename-then-open rather than by
  truncate-in-place, so the active log path is replaced through the logger's
  own file-rotation flow instead of wrapper-managed mutation,
- on POSIX systems, rename-based rotation can replace an open path while
  readers or tailers still hold the old inode; on Windows, the maintenance
  thread must coordinate file-handle release and reopen behavior through
  `sc-observability`'s platform-aware rotation path,
- `sc-compose` does not implement its own Windows file-lock workaround or
  alternate rotation algorithm; it relies on the `sc-observability`
  maintenance thread to perform platform-correct rotation and retained-log
  cleanup,
- CLI shutdown calls the logger's `shutdown()` path so registered sinks flush
  before process exit.

### 19.4 Public API Paths

The normative public API paths for this design are:

- `sc_composer::compose`
- `sc_composer::compose_with_observer`
- `sc_composer::Renderer`
- `sc_composer::observer::CompositionObserver`

### 19.5 Event Shape and Emission Points

The composition pipeline calls the local `CompositionObserver` hooks with the
typed event structs. The CLI adapter maps those events into concrete logger
records with stable `target`, `action`, and `message` fields that describe:

Message rules:

- `message` is a short human-readable summary of the event outcome.
- Structured fields, not `message`, carry schema-relevant details.
- `message` is human-readable and not contract; tests assert codes and
  structured fields, never `message` text.

The CLI also emits command lifecycle events with stable `target`, `action`,
and `message` fields for:

- command start,
- command completion,
- command failure.

The adapter-owned mapping is:

| `sc-compose` event source | `LogEvent.target` | `LogEvent.action` | `LogEvent.message` | Other `LogEvent` fields |
| --- | --- | --- | --- | --- |
| command start | `compose.command` | `started` | human-readable summary such as `render started` | `fields` include command name and relevant mode flags |
| command end, success | `compose.command` | `completed` | human-readable summary such as `render completed` | `fields` include command name, elapsed time, and output mode; `outcome` is success |
| command end, failure | `compose.command` | `failed` | human-readable summary such as `render failed` | `fields` include command name, exit code, elapsed time, and output mode; `outcome` is failure; `diagnostic` is attached when available |
| resolve attempt or outcome | `compose.resolve` | phase-specific action such as `attempt`, `resolved`, or `failed` | concise resolver summary sentence | `outcome` reflects success/failure; `diagnostic` is attached for failures; resolver traces or selected paths live in `fields` |
| include-expand outcome | `compose.include_expand` | phase-specific action such as `expanded` or `failed` | concise include-expansion summary sentence | include stack and path details live in `fields`; failures attach `diagnostic` |
| validation outcome | `compose.validate` | phase-specific action such as `completed` or `failed` | concise validation summary sentence | validation counts and policy decisions live in `fields`; failures attach `diagnostic` |
| render outcome | `compose.render` | phase-specific action such as `completed` or `failed` | concise render summary sentence | render metadata lives in `fields`; `outcome` and `diagnostic` reflect success/failure |

This mapping is intentionally adapter-owned so `sc-observability` preserves a
generic logging contract and command lifecycle events remain CLI-owned.

## 20. Extensibility

The release architecture keeps room for future extensions without destabilizing
the core behavior.

Expected extension points:

- typed variable schemas,
- remote include providers,
- template caching,
- custom resolver policies,
- richer frontmatter metadata consumers,
- template-pack lifecycle commands beyond `add`,
- named render for multi-template packs.

Trait openness decisions:

- sink traits are open extension points for embedded hosts,
- `ResolverPolicy` is open because caller-specific path policy is an explicit
  product requirement,
- value-model and metadata extension points remain narrow by design:
  finite recursive JSON/YAML-compatible values are open in the initial release,
  but hooks and arbitrary manifest-driven behavior remain deferred.

## 21. Structured Input And HTML Report Architecture

This section describes the shipped H1-H4 architecture plus the explicit H5+
boundary. It must not be read as license to silently expand the delivered
contract.

### 21.1 Input Model Expansion

The shipped structured-input track expands `InputValue` to support:

- object/map values with string keys,
- arrays of objects,
- nested object trees and recursive arrays needed for report composition,
- repeated report sections such as `sprints`.

Finite nested arrays are supported by E.1. Examples such as
`sprints[].checks[]` are valid input shapes; bracket notation remains an
illustrative template-data notation rather than `VariablePath` grammar.

### 21.2 Variable Resolver Behavior

Resolver and merge behavior for structured inputs must remain consistent with
the existing precedence model:

1. explicit input variables
2. environment-derived variables
3. `template.json` `input_defaults`
4. frontmatter defaults

Additional structured-input rules:

- `VariableName` remains a top-level key only. Discovery of `{{ pr.number }}`
  yields `pr`, not `pr.number`.
- Required nested references use a separate `VariablePath` concept rather than
  reusing `VariableName`.
- `VariablePath` grammar is dotted segments of alphanumeric, underscore, and
  hyphen characters such as `pr.number` or `report.plan_url`.
- H1/H2 `VariablePath` does not support bracket notation. Any prose examples
  using `[]` describe future shape, not the H1/H2 path grammar.
- Nested required-variable satisfaction walks the `InputValue` tree by path
  segment.
- The traversal semantics are:
  - missing top-level key -> `ERR_VAL_MISSING_REQUIRED`
  - missing nested segment inside a present object -> `ERR_VAL_MISSING_NESTED_FIELD`
  - scalar where an object is required for the next segment -> `ERR_VAL_SHAPE_MISMATCH`
- Structured variable defaults are replaced, not deep-merged, at the top-level
  variable boundary. When an explicit input and a frontmatter default both
  provide the same top-level variable key, the explicit input replaces the
  entire default value.
- Extra-variable policy from FR-2b applies at the top-level variable boundary
  only. Fields inside a provided object that the template never accesses are
  always accepted and do not trigger extra-input diagnostics.
- Extra-input detection therefore operates on discovered top-level keys such as
  `pr` and `sprints`, not on nested paths such as `pr.number`.

### 21.3 Structured Input Sources

`--var-file`

- remains the primary structured-input ingress,
- parses JSON or YAML objects,
- carries recursive JSON/YAML-compatible values in this phase.

`--var key=value`

- remains string-only,
- does not gain ad hoc object parsing or dotted-key assembly in this phase.

Frontmatter defaults

- gain structured-value support in H1 using the same `InputValue` type and the
  same validation gate as `--var-file`,
- accept recursive JSON/YAML-compatible values at any finite depth.

`template.json` `input_defaults`

- gain structured-value support under the same recursive rules as frontmatter
  defaults.

### 21.4 Validation Impact

`validate`

- must report missing nested field paths,
- must reject malformed objects and unsupported scalar/key shapes with stable
  diagnostics,
- may validate field presence and supported shape without growing into a full
  schema language.

### 21.5 Frontmatter And Token Discovery Impact

`required_variables`

- remains the declaration surface for required inputs,
- must support nested field paths such as `pr.number` and `report.plan_url`.

`frontmatter-init`

- must discover nested references such as `{{ pr.number }}`,
- must discover loop-body references such as
  `{% for sprint in sprints %}{{ sprint.id }}{% endfor %}`,
- must attribute `{{ sprint.id }}` inside that loop to the array variable
  `sprints`, not to `sprint` or `sprint.id`,
- requires scope-aware token scanning. A regex identifier sweep without scope
  tracking cannot distinguish loop-bound names from context variables,
- H2 resolves the spike in favor of a hand-rolled `for`/`endfor` scope
  tracker. MiniJinja does not expose a stable public AST interface for this
  use case, while the scope tracker covers the required discovery contract
  without coupling `sc-composer` to parser internals,
- the scope tracker collects identifiers from loop iterable expressions before
  binding loop locals, then ignores loop-bound names inside the loop body,
- must emit understandable generated field paths instead of opaque flattened
  names.

### 21.6 H4 Wrapper-Owned Orchestration Pattern

The HTML sprint-report track uses the structured-input expansion for a bundled
single-panel `sprint-report-html` example and wrapper integration.

Architectural boundaries:

- `sc-compose` owns rendering,
- the example/template pack owns the HTML structure,
- H3 keeps the bundled example as a single flat file
  `examples/sprint-report-html.html.j2`,
- directory-based example layout is deferred beyond H4,
- filename-aware `AutoEscape::Custom("sc-compose-html")` applies to
  `.html.j2`, `.htm.j2`, `.xml.j2`, and `.xhtml.j2` templates. The shared
  formatter escapes markup and represents XML-illegal control bytes with the
  legal replacement-character NCR `&#xfffd;`; see
  [FR-14 and its FIX-278 clarification](requirements.md#fr-14-html-template-output),
- wrapper tooling such as `/sprint-report` owns open/display behavior and is
  documented in [`.claude/skills/sprint-report/SKILL.md`](../.claude/skills/sprint-report/SKILL.md),
- the wrapper-owned orchestration flow is:
  1. build one structured JSON payload,
  2. call `sc-compose examples sprint-report-html --var-file ... --output ...`,
  3. let the wrapper write and optionally open the rendered output file,
- wrapper-owned orchestration may write one rendered HTML artifact and open it
  after render, but it does so by calling existing `sc-compose` commands rather
  than introducing multi-render orchestration, hooks, or browser behavior into
  the CLI,
- no hook execution is added to `sc-compose` for this phase.

### 21.7 H5+ Follow-On Boundary

Follow-on work may explore:

- multi-panel HTML/XHTML report composition,
- wrapper-level `--open` or application-selection behavior,
- optional post-render hook designs that remain outside `sc-composer` and do
  not become implicit `sc-compose` behavior without an explicit later
  architecture amendment.

### 21.8 Source Composition Identity

The native `@<path>` include expansion path is the ownership point for source
composition discovery. It returns a first-seen, path-deduplicated manifest of
canonical local sources and ordered include occurrences, then delegates the
per-file and composition calculations to the published `sc-sha`
operations. `sc-composer` does not maintain a second hash implementation.

The resulting `CompositionFingerprint` is exposed alongside the expanded
template and successful composition result. MiniJinja dependency statements
remain a separately tested inspection/loading capability until they are wired
to this same manifest contract; they must not grow a second fingerprint
algorithm. The standalone `sc-sha-python` package is a thin maturin adapter
with no dependency on `sc-compose`, `sc-composer`, or ATM runtime packages.

Native includes may use a statically enumerable conditional path expression,
such as `@<{{ "partials/item.md" if mode == "item" else "partials/other-item.md" }}>`.
The include walker hashes both branch
candidates and preserves the condition in the expanded template so rendering
still selects one branch. Other dynamic targets remain
`ERR_INCLUDE_DYNAMIC_UNRESOLVED` and cannot produce a cacheable fingerprint.

## Phase V external documentation adapter contract

FR-26 uses the external `docli` binary from pinned `sc-docli` 0.4.0; the
workspace takes no docli crate dependency. V4 folds the shared command
registration and thin live-Clap serializer into its existing CLI repair:
`sc-compose reference --json` emits the normal diagnostic envelope with
`payload.model` carrying docli's neutral command tree. Walk the actual
CommandFactory model, including usage, options/arguments, defaults, choices
and recursive subcommands; do not maintain a command inventory.

V8's thin `scripts/generate_cli_reference.py` extracts that model, invokes
`docli generate --input MODEL --html HTML_DIR --markdown MARKDOWN_FILE`, and
provides `--output-dir PATH --write|--check`. Without the output override,
the production outputs are `site/cli/index.html` and
`crates/sc-compose/docs/reference/cli-reference.md`. Check mode generates in
a temporary directory, compares bytes and refuses drift. It never rewrites
the expected files on a failed check. V8 tests with temporary consumer outputs;
V6 alone commits final production references after the final CLI model exists.
V8 owns registration and current/stale production-path tests of the supported
consumer preflight_checks entry; V6 consumes it after V8 on final references.
The supported entry runs the same --check command
on every publish. No separate documentation engine or competing generator.
The same generator passes `--error-catalog-dir docs/errors`, so the error reference is generated from `docs/errors` into `site/cli/errors/`, and the same `--check` refuses drift there. After changing a catalog with `SC_ERROR_CATALOG_UPDATE=1` (delete the stale `docs/errors/*.errors.json`, then run the tests), run `python3 scripts/generate_cli_reference.py --write` and commit `site/cli/`.
Current implementation limitation, separate from this guarantee: individual
publish workflows are not yet mechanically gated by the Release Preflight
entry (FR-26).

Model/CLI reference: [official docli usage](https://github.com/randlee/docli).
