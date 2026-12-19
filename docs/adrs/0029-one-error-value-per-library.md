# ADR-0029: sc-error, One Shared Error Value Driven by Declared Code Rows

## Status

Accepted (2026-12-18, by Rand Lee: "approve"). Proposed by arch-comp the same day. Supersedes
ADR-0028 D1-D3 where they differ. Implementation: phase aa, after the
prototype gate in wave 1 passes.

## Approval provenance

| Decision | Words (Rand) |
|---|---|
| Reduce through architecture, not dedupe | 2026-12-15: "you are trying to remove code without making architecture more efficient" |
| Scope of this proposal | 2026-12-18: "an efficient design proposal that will have maximum impact w/ respect to code maintainence and consistent error handling following https://github.com/randlee/hexide principals" |
| Version: minor bump for the repo | 2026-12-18: "we will do a minor++ version bump for sc-compoe repo" |
| Gate on contract, not lines; sc-error counted outside the repo | 2026-12-18: "yes, I am in agreement about this. in reality sc-error line count will be outside sc-compose (repo) count anyhow." |
| Catalog for sc-docli | 2026-12-18: "generate a file (likely json) from sc-error compile step that can be picked up by docli (sc-docli) and documentation created ... error codes per crate/module and possibly some links back to cli/http" |
| Ends error-code discussions across repos | 2026-12-18: "I look at this tool and ending discussions about how error codes are handled across all repos." |
| Crate name `sc-error` | 2026-12-18: "sc-error approved" |
| Accepted, with the crate moving into the sc-observability repository | 2026-12-18: "moving the crate into the sc-observability repository"; "approve" |
| One general error tool, shared with ATM | 2026-12-18: "I am thinking this would be a general error tool. that way when sc-composer crate is used in atm, we could have atm use the same tool and it would pick up sc-composer errors as well as it's own." |
| A macro writes each error once | 2026-12-18: "wouldn't a macro allow the errors to be written once and the supporting infrastructure generated?" |
| Logger method; sc-error moves to sc-observability | 2026-12-18: "once we move sc-observability to sc-error, we could create a method on logger"; "we should move sc-error to sc-observability when we do #2" |
| Error text is excluded constant data | 2026-12-14 (ADR-0028): "With move to const error/messages (which are excluded)" |

## Context

Raw file counts at develop `bfcfa8e2` (grep, not sc-lint; they include files
sc-lint excludes today as data-only). The wave-1 prototype reports sc-lint
numbers; the `plan.toml` caps are the only hard limit.

| Crate | Error types today | Error code lines now |
|---|---|---|
| sc-composer | `ComposeError` over 5 families, `ExtractError`, 6 smaller types; 96 codes | ~2,206 |
| sc-composer-beads | `BeadComposeError` (48 variants, 48-arm `spec()`), `BeadErrorClass`, own `fill!` | ~1,319 |
| sc-compose-reports | 12 types, ~44 variants, carrying composer `DiagnosticCode`s | ~250 |
| sc-compose-packs | `PackError`, `pack_error!` | ~60 |
| sc-compose (CLI) | `CommandError`; two class-to-exit matches | ~200 |
| bindings/python | 3 class matches; 96 hand-kept code names in `.pyi` | ~340 |
| sc-composer-beads-python | mapping fn; 16 + 15 hand-kept names | ~120 |
| **Total** | | **~4,250** |

The same fact is written several times. The 96 composer codes are in
`DiagnosticCode`, `ALL_CODES`, `CODE_ROWS`, `_native.pyi` and the registry doc.
Each beads code is a `*_CODE` const and also a `BeadCode` row. Class-to-outcome
is matched by hand three times (`command_error.rs:227`, `commands/bead.rs:232`,
`bindings/python/src/errors.rs:66`). The verbatim-prefix path rule exists twice
(`sc-composer/src/path_utils.rs`, `sc-composer-beads/src/paths.rs`). These
duplicates caused phase z defects: comp-upes9 (path display mismatch on
Windows), comp-7ddcd and comp-iu9g (read failures reported as parse errors).

ADR-0028 moved text into constants but kept one Rust variant per error and
one match arm per variant per outcome. That shape is what grows the code.

## Decision

Hexide defaults 1 (one source of truth), 2 (errors are values with stable
ids), 6 (data over code), 7 (effects injected) and 17 (abstraction earned:
sc-compose libraries and ATM are two consumers).

### D1. sc-error holds the infrastructure, written once

A new crate `sc-error`, pure, with no dependencies, generic (nothing in it
names sc-compose or ATM). It starts in this repo as `crates/sc-error`, is
published to crates.io, and moves to the sc-observability repository when
`log_error` (D6) is built there; the crate name and API do not change in the
move. It stays a separate crate so libraries and wheels never link logging.

```rust
pub struct ClassRow { pub name: &'static str }            // declared by each library
#[derive(Clone, Copy)] pub struct Class(&'static ClassRow); // the row is the identity
pub enum Severity { Error, Warning, Info }
pub struct CodeRow { pub wire: &'static str, pub class: Class, pub severity: Severity,
                     pub message: &'static str, pub hint: &'static str }
#[derive(Clone, Copy)] pub struct Code(&'static CodeRow);  // the row is the identity
pub struct Error { code: Code, args: Vec<String>,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
    detail: Option<Box<dyn std::any::Any + Send + Sync>> }
impl Error { pub fn new(code: Code, args: impl IntoArgs) -> Self;
    pub fn with_source(self, e: impl Into<Box<..>>) -> Self;
    pub fn with_detail<T: Any + Send + Sync>(self, d: T) -> Self;
    pub fn with_class(self, class: Class) -> Self;
    pub fn with_message(self, message: impl Display) -> Self;
    pub fn from_code(code: Code, detail: impl Display) -> Self;
    pub fn uncoded(class: Class, message: impl Display) -> Self;
    pub fn detail<T: Any>(&self) -> Option<&T>;
    pub fn code(&self) -> Option<Code>; pub fn class(&self) -> Class;
    pub fn message(&self) -> String; pub fn hint(&self) -> &'static str;
    pub fn fields(&self) -> ErrorFields<'_>; }  // code, class, severity, message, hint, sources
pub fn fill(template: &str, args: &[&dyn Display]) -> String;
```

Classes are declared by the library that owns them, like codes (revision
2026-12-18, before any implementation: a fixed generic class set cannot keep
the v1.9.0 contract, because the composer's seven classes map to distinct
Python exception types such as `ScResolveError` and `ScIncludeError`). The
composer declares Resolve, Include, Validation, Render, Config and Extract;
beads, reports and ATM declare their own. Notices are `Severity::Warning` or
`Info` rows, not a class. Adapters key their exit and exception tables by
`Class`, so v1.9.0 exit status and exception types are kept exactly.

### D2. Each library declares its errors once with `error_codes!`

```rust
sc_error::error_codes! {
    classes { GRAPH, POUR }
    BEADS_GRAPH_CYCLE(node, edge) => GRAPH, Error,
        "graph has a cycle through {node}", "remove the edge {edge}";
}
// expands, inside the declaring library, to: a `codes` module with the class
// and row statics, upper-case `Class` and `Code` consts and `codes::ALL`
// (never glob-exported); and one constructor per row whose parameters are
// the row's placeholders, so a wrong argument count is a compile error:
//   pub fn beads_graph_cycle(node: impl Display, edge: impl Display) -> Error
```

sc-composer and sc-composer-beads each have one `codes.rs` holding only this
call. sc-compose-reports and sc-compose-packs declare no codes and no classes:
they already return composer codes in v1.9.0, so they build errors with
sc-composer's constructors (for example `err_config_parse(..)`; a constructor
is the row name lower-cased, prefix kept) and add context
and source. The wire string
comes from the name, so they cannot drift. Codes are prefixed per owner
(`ERR_`/`WARN_`/`INFO_`, `BEADS_`, and `ATM_` in ATM). A test in each adapter
checks that no wire string repeats across the `ALL` lists it links.

Every library returns `sc_error::Error`; `ComposeError`, `BeadComposeError`,
`ReportsError` and `PackError` become aliases of it. A foreign type takes no
inherent methods or foreign-trait impls, so library-specific accessors
(`recovery_hints()`, `diagnostics()`, JSON serialization) become free
functions or a library-local extension trait, for example
`pub fn error_json(err: &Error) -> serde_json::Value` in sc-composer-beads;
each is named in its bead and listed in CHANGELOG. Families,
`ExtractError`, the report error enums, `BeadErrorClass`, `DiagnosticCode`,
`ALL_CODES`/`CODE_ROWS`, duplicate `*_CODE` consts and every per-variant
`code()`/`spec()`/`recovery()` match are removed. Payloads that are contract
(beads `GraphApplyPartial`, validation diagnostic lists) are typed details.
A row's `hint` holds a fixed hint; a hint that depends on values (v1.9.0
`RecoveryHintKind::InspectPath { destination }` and similar) is a
`RecoveryHints` detail attached where the error is built. A code raised by more than one
family keeps v1.9.0's family class (four composer codes, ADR-0028 D2.3):
`Error::with_class(self, class: Class) -> Self` sets it where the error is
built, and `class()` returns it before the row's class. `Class` and `Code`
compare by row address (`core::ptr::eq`). `fill` never panics: a missing
argument renders as a visible marker.

Line counting: a macro call is not a data-only file, so the rows count
toward budgets (about one line per code). That is accepted; no sc-lint
change is requested.

Call sites that do not fit one fixed message per code (revision 2026-12-18,
from the round-2 plan review):

- Several messages for one code: the row's template is `{detail}` and the
  call site passes `fill(CONST, ..)` from its existing message constant.
- A code chosen at run time: `Error::from_code(code: Code, detail: impl
  Display) -> Error` is the one sanctioned non-constructor entry point.
- An error v1.9.0 reports with no code (a render error from
  `Renderer::with_delimiters`): `Error::uncoded(class: Class, message: impl
  Display) -> Error`; `code()` returns `Option<Code>` and the `--json` `code`
  field stays absent, as in v1.9.0. No wire code is added.
- Location: render location is a `RenderLocation` detail read by free
  functions `error_location(&Error)` and `error_column(&Error)`; a message
  that v1.9.0 rewrites after locating is built located, or set once with
  `Error::with_message(self, message: impl Display) -> Self`.
- `backtrace()` is removed (CHANGELOG); its test is converted to assert the
  source chain through `fields()`.
- `WriteError`, `OutputCheckError` and `InvalidInputValueError` stay as types
  and carry `sc_error::Code` in place of `DiagnosticCode` (CHANGELOG).
- Beads `stage()` becomes a `BeadStage` detail read by
  `error_stage(&Error) -> Option<BeadStage>`.

### D3. One outcome table per adapter

- `sc_error::Class` is the only class type; each library declares its classes.
  sc-composer keeps `NOTICE` as a class (WARN_/INFO_ rows): exit 0 and the
  base Python exception, with the same `--json` `class` value as v1.9.0.
- The CLI holds one `CLASS_EXIT: &[(Class, i32)]` in `exit_codes.rs` and
  reads it for every library error. The second match in `commands/bead.rs` is
  removed.
- Each wheel holds one `CLASS_EXCEPTION` table. Each wheel exports
  `error_codes()` built from the `ALL` lists it links; the `.pyi` code names are checked against
  it by a test in the existing Python test job (Hexide rust-python rule 12).
  The hand-kept `__init__.py` list goes.

### D4. One helper per rule

`sc_error::fill` is the only message formatter; `msg!` and beads `fill!` go.
`public_path_display` (sc-composer) is the only verbatim-prefix rule; beads
`paths.rs` calls it.

### D5. Contract

Unchanged versus v1.9.0: codes, exit status, `--json` fields, Python exception
types, `recovery` arrays. No wire code is added or renamed. Departure from Hexide rust-python rule 1
(errors as values in Python): the wheels keep raising their v1.9.0 exception
types, because those are shipped contract. Message wording is not contract;
each library keeps one table test that renders every row.

Proof: before any conversion, a contract table is captured from the base
build: for every error path a test reaches, (wire code, class, exit status,
`--json` bytes minus message text, Python exception type). After conversion
the same table must match. Test assertions stay unchanged; constructing and
matching sites in tests are converted mechanically, because the variants they
name are removed.

### D6. Logging through the logger

The CLI logs an error from `Error::fields()` in `observer_impl.rs` until
sc-observability ships `Logger::log_error(&sc_error::Error)`; then the CLI
calls that and its own function is removed. `log_error`, and moving
`sc-error` into the sc-observability repository, are that repository's work
and do not block phase aa.

### D8. Crossing bindings

From a survey of randlee/beads-task-issue-tracker (2026-12-18): a Tauri app
whose ~60 commands return `Result<T, String>`, with the UI classifying
errors by substring. It shows what each kind of binding needs.

- **Python and Go (UniFFI):** an adapter in the binding crate maps `Error`
  to its exception or error record (`code`, `class`, `message`, `hint`). No
  feature in `sc-error`.
- **CLI:** `CLASS_EXIT` and `--json` from `fields()` with the CLI's own JSON
  writer. No feature in `sc-error`.
- **serde consumers (Tauri commands, HTTP problem+json):** need `Serialize`
  on the error itself, which the orphan rule keeps out of the consumer. This
  becomes an optional, default-off `serde` feature on `sc-error` that
  serializes `ErrorFields`. It is built when the first serde consumer adopts
  `sc-error`, not in phase aa (Hexide default 17).
- **Details:** `detail` is `Any` and is readable only by Rust code that knows
  the type. A detail that must cross a binding is converted by the adapter
  that knows it, as beads `error_json` does today. A general serializable
  detail hook is added with the `serde` feature, not before.
- **Code lists for other languages** (TypeScript unions, Python and Go
  constants) are generated from the D7 catalog files, not from Rust.

## Prototype gate (before any implementation wave)

Wave 1 drafts `sc-error`, converts sc-composer-beads, and converts a thin
slice of sc-composer (a notice, a diagnostic-list detail, an `ExtractError`
path, a family call site, `ERR_CONFIG_PARSE` with several messages, and the
run-time code choice at `renderer.rs:484`) on a `proto/` branch.

- Go: `cargo test --workspace` and the real-bd suite (pinned bd) pass; the
  contract table (D5) matches; `sc-error` names nothing from any one repo
  (ANC-009).
- Line counts are measured and reported, not a stop condition (Rand,
  2026-12-18). sc-compose crates are counted per crate with sc-lint 0.8.9;
  the files the change deletes or replaces count as production before and
  after. `sc-error` is counted on its own: it leaves this repository
  (D1), so its lines are outside sc-compose's totals. No sc-compose crate may
  exceed its `plan.toml` cap.
- No-go: the phase stops after wave 1 and the failure is reported.

### D7. Error catalog for documentation

Agreed with doc-lead@docli, 2026-12-18. docli will read these catalogs and
merge overlays in its Phase F (new docli work; today docli reads
`error_codes` only inside a CLI model). docli maps `code` to `code`,
`message` to `meaning` with `description` as the long-form body, and
`exit_status` to `exit_code`; the catalog keeps its own field names.

- **Source.** `error_codes!` emits a `CATALOG` constant (or fn) per crate. It
  writes no files during compilation.
- **Files.** One committed file per crate, `docs/errors/<crate>.errors.json`,
  and one overlay file per adapter, keyed by code. A snapshot test serializes
  `CATALOG`; it regenerates the file only under an explicit command or
  environment variable and otherwise fails on any diff (the same pattern as
  sc-runtime#436 for OpenAPI). `<cli> errors --json` may print the same data.
- **Base fields** (per crate): `schema: "sc-error/catalog/1"`, crate,
  version, classes `[{name, description}]`, and errors `[{code, crate,
  module, class, severity, message, placeholders: [{name, type?,
  description?}], hint, description (markdown), since, deprecated?}]`.
- **Overlay fields** (per adapter, keyed by code): `exit_status` (CLI),
  `python_exception` (wheels), and `raised_by: [link]`. A link is typed:
  `{kind: "cli", command: ["sc-compose", "render"]}`, `{kind: "http",
  method, path}` or `{kind: "http", operation_id}`, `{kind: "mcp", tool}`,
  `{kind: "doc", path}`.
- **Uniqueness.** A wire code is unique across the whole catalog namespace,
  which is every crate that can reach one consumer; owner prefixes (`ERR_`,
  `BEADS_`, `ATM_`) keep it so. docli rejects a code in two base files, or an
  overlay field that disagrees with its base, as `DOCLI.INPUT_INVALID`.
- **Schema.** `schemas/catalog-1.json` ships with `sc-error` and is the
  contract docli validates against: `severity` is a closed enum
  (`error`, `warning`, `info`) and required fields are marked explicitly. A
  fixture catalog and overlay in `sc-error`'s tests double as docli's golden
  input. Adding an
  optional field stays at `/1`; removing or renaming a field, or changing a
  type, is `/2`. docli reads the current and previous major version and keeps
  unknown keys.
- **Fields `sc-error` cannot know** (`description`, `since`, placeholder
  types) are optional macro row attributes, so the catalog stays one source.

## Consequences

- Adding an error is one row plus its call site. No enum, match or stub edit.
- ATM can depend on `sc-error` and receive sc-composer errors as its own error
  type, with no conversion layer.
- CLAUDE.md gains a boundary rule: `sc-error` depends on nothing in this repo;
  any crate may depend on it.
- The net reduction is measured by the prototype, including `sc-error`'s
  own lines. The `error_codes!` rows count toward budgets (D2).
- Removed public types (families, report error enums, `BeadErrorClass`,
  `DiagnosticCode`) break library callers: one CHANGELOG line each. The repo
  releases them as a minor bump, 1.9.0 to 1.10.0 (Rand, 2026-12-18); no
  crate takes a major bump.
