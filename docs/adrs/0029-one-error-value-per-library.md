# ADR-0029: sc-error, One Shared Error Value Driven by Declared Code Rows

## Status

Accepted (2026-12-18, by Rand Lee: "approve"). Proposed by arch-comp the same day. Supersedes
ADR-0028 D1-D3 where they differ. Implementation: phase aa.

Scope ruled 2026-12-19 (Rand, comp-phase-aa.3: "option a"): `sc-compose-config` is in this phase
(it declares the six `WARN_CONFIG_*` rows); `sc-sha` and its adapters are out.

Amended 2026-12-18 (arch-comp) to match the measured prototypes (branches and commits in
`docs/plans/phase-aa/intent.md`, Bead rules 1), which replace the first draft wherever they
differ. The remaining-composer conversion is cut in wave 2 from them; it does not reopen D1 or D2.

Amended 2026-12-19 (arch-comp, Rand review; one line per change in `docs/plans/phase-aa/intent.md`, section
'Rand review 2026-12-19'): `sc-error` starts at version 0.1.0 and versions independently of the workspace (D1,
Publishing and Consequences); `error_codes!` checks placeholders at compile time (D1); five decisions of the
first draft's Appendix A are restored under D1.

Amended 2026-12-19 (arch-comp, wave 1 triage of comp-phase-aa.57, .59 and .61): `CATALOG` no longer repeats
each row's facts (D1, D7), and the macro checks at compile time that a row's class is declared in the same call (D1).

Amended 2026-12-21 (phase ab; D9): the sections above D9 keep the text they were accepted with. Three
things they describe no longer exist: `Error::uncoded`, the `ErrorJson` wrapper (every surface emits
`Error::to_json`), and exceptions raised by the wheels (they return `T | ScError`; a missing, surplus or
unknown argument stays a Python `TypeError`). Where an earlier section names one of them, D9 applies.

Amended 2026-12-25 (D11): `error_codes!` becomes a procedural macro in `sc-error-macros`. Earlier text that says sc-error has no
dependencies, that no proc-macro is allowed, or that a row names its constructor is superseded by D11.

Amended 2026-12-27 (D12): both crates move to their own repository, randlee/sc-error, not to sc-observability.

## Rulings by Rand

- **RULED (semver; decision bead comp-phase-aa.2, closed).** requirements.md
  section 6 (lines 2559-2571) and ADR-0010 (lines 37-46) require a major release
  for a breaking sc-composer API. This ADR removes public types (Consequences) and
  Rand ruled a minor bump, 1.9.0 to 1.10.0 (2026-12-18). Record bead
  comp-phase-aa.14 writes a named, narrow exception for this change into
  requirements section 6 in ADR-0010's style, citing that ruling; the version bead
  (w3_4) lands after it.

## Approval provenance

Rand quotes that are anchors (ANC-001 to ANC-005, ANC-007, ANC-009) are in `docs/plans/phase-aa/anchors.json` only; these are the ones no anchor holds.

| Decision | Words (Rand) |
|---|---|
| Gate on contract, not lines; sc-error counted outside the repo | 2026-12-18: "yes, I am in agreement about this. in reality sc-error line count will be outside sc-compose (repo) count anyhow." |
| Catalog for sc-docli | 2026-12-18: "generate a file (likely json) from sc-error compile step that can be picked up by docli (sc-docli) and documentation created ... error codes per crate/module and possibly some links back to cli/http" |
| Crate name `sc-error` | 2026-12-18: "sc-error approved" |
| Logger method; sc-error moves to sc-observability | 2026-12-18: "once we move sc-observability to sc-error, we could create a method on logger"; "we should move sc-error to sc-observability when we do #2" |
| Error text is excluded constant data | 2026-12-14 (ADR-0028): "With move to const error/messages (which are excluded)" |

## Context

Raw file counts at develop `bfcfa8e2`, whose code equals the plan base `7ab93a75ab81ced88407e38c2f877953f92c25a4` apart from five lines in `sc-composer/src/types.rs` (grep, not sc-lint; they include files
sc-lint excludes today as data-only). The prototypes report sc-lint numbers;
the `plan.toml` caps are the only hard limit.

| Crate | Error types today | Error code lines now |
|---|---|---|
| sc-composer | `ComposeError` over 5 families, `ExtractError`, 6 smaller types; 96 codes | ~2,206 |
| sc-composer-beads | `BeadComposeError` (48 variants, 48-arm `spec()`), `BeadErrorClass`, own `fill!` | ~1,319 |
| sc-compose-reports | 12 types, ~44 variants, carrying composer `DiagnosticCode`s | ~250 |
| sc-compose-packs | `PackError`, `pack_error!` | ~60 |
| sc-compose-config | `ConfigWarning` (6 variants, a 6-arm `code()` of `WARN_CONFIG_*` strings, `Display`) | ~87 (`lib.rs:146-252`) |
| sc-compose (CLI) | `CommandError`; two class-to-exit matches; `config_warning_code` | ~200 |
| bindings/python | 3 class matches; 96 hand-kept code names in `.pyi` | ~340 |
| sc-composer-beads-python | mapping fn; 16 + 15 hand-kept names | ~120 |
| **Total** | | **~4,340** |

The same fact is written several times. The 96 composer codes are in
`DiagnosticCode`, `ALL_CODES`, `CODE_ROWS`, `_native.pyi` and the registry doc.
Each beads code is a `*_CODE` const and also a `BeadCode` row. The six
`WARN_CONFIG_*` wire strings are written in `sc-compose-config`
(`ConfigWarning::code`), again in sc-composer's `DiagnosticCode` and code
table, and mapped a third time in the CLI (`config_context.rs`
`config_warning_code`). Class-to-outcome is matched by hand three times
(`command_error.rs:227`, `commands/bead.rs:232`, `bindings/python/src/errors.rs:66`).
The verbatim-prefix path rule exists twice (`sc-composer/src/path_utils.rs`,
`sc-composer-beads/src/paths.rs`). These duplicates caused phase z defects:
comp-upes9 (path display mismatch on Windows), comp-7ddcd and comp-iu9g (read
failures reported as parse errors).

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

The public API is below. It is the signature set of the sc-error prototype commits listed
under Status (compiled verbatim by a throwaway crate; the real crate matches).

```rust
// ---- row.rs
pub struct ClassRow { pub name: &'static str }
#[derive(Clone, Copy)] pub struct Class(&'static ClassRow);      // Eq/Hash by address; Debug/Display
impl Class {
    pub const fn new(row: &'static ClassRow) -> Self;
    pub const fn name(self) -> &'static str;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity { Error, Warning, Info }
impl Severity { pub const fn as_str(self) -> &'static str; }     // + Display
pub struct CodeRow {
    pub wire: &'static str, pub class: Class, pub severity: Severity,
    pub message: &'static str, pub hint: &'static str,
    pub params: &'static [&'static str],      // placeholder names, in constructor order
    pub shares_wire: bool,                    // declared variant of an earlier wire
}
#[derive(Clone, Copy)] pub struct Code(&'static CodeRow);        // Eq/Hash by address; Debug/Display
impl Code {
    pub const fn new(row: &'static CodeRow) -> Self;
    pub const fn wire(self) -> &'static str;
    pub const fn class(self) -> Class;
    pub const fn severity(self) -> Severity;
    pub const fn message(self) -> &'static str;
    pub const fn hint(self) -> &'static str;
    pub const fn params(self) -> &'static [&'static str];
    pub const fn shares_wire(self) -> bool;
}

// ---- error.rs
#[derive(Clone)] pub struct Error { /* private */ }
pub struct ErrorFields<'a> {                                      // Debug, Clone
    pub code: Option<Code>, pub class: Class, pub severity: Severity,
    pub message: &'a str, pub hint: String,
    pub sources: Vec<&'a (dyn StdError + 'static)>,
}
impl Error {
    pub fn new(code: Code, args: &[&dyn Display]) -> Self;
    pub fn from_code(code: Code, detail: impl Display) -> Self;
    pub fn uncoded(class: Class, message: impl Display) -> Self;
    pub fn with_source(self, source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self;
    pub fn with_detail<T: Any + Send + Sync>(self, detail: T) -> Self;
    pub fn with_class(self, class: Class) -> Self;
    pub fn with_message(self, message: impl Display) -> Self;
    pub fn detail<T: Any>(&self) -> Option<&T>;
    pub fn code(&self) -> Option<Code>;
    pub fn class(&self) -> Class;
    pub fn severity(&self) -> Severity;
    pub fn message(&self) -> &str;
    pub fn hint(&self) -> String;
    pub fn fields(&self) -> ErrorFields<'_>;
}
// impl Display (message only), Debug, std::error::Error (source()), Clone, Send + Sync + 'static

// ---- fill.rs
pub fn fill(template: &str, args: &[&dyn Display]) -> String;

// ---- check.rs (table-test helpers for adapters)
pub fn uncovered_classes<T>(table: &[(Class, T)], classes: &[Class]) -> Vec<Class>;
pub fn duplicate_wires(lists: &[&[Code]]) -> Vec<&'static str>;

// ---- macros.rs
pub struct Catalog { pub crate_name: &'static str, pub version: &'static str,
    pub classes: &'static [Class], pub errors: &'static [CatalogEntry] }   // classes is CLASSES
pub struct CatalogEntry { pub code: Code, pub module: &'static str, pub description: &'static str }
// wire, class, severity, message, hint, placeholders (params) and shares_wire are read through the Code
// getters; the macro writes each of them once, into the CodeRow. There is no CatalogRow.
// macro sc_error::error_codes! { .. } (#[macro_export]); hidden sc_error::__private::{class_declared, ctor_matches, last, placeholders_match}
```

The first draft differed in five places, all settled by the prototype: `IntoArgs` is `&[&dyn Display]`; `hint()`
returns `String` because a hint may carry a placeholder; `CodeRow` gains
`params` and `shares_wire`; `message()` is `&str`; and `Error` holds a
type-keyed set of details, not one `Option<Box<dyn Any>>`. The `Error` layout
is private. Callers use the getters only.

Classes are declared by the library that owns them, like codes (revision
2026-12-18, before any implementation: a fixed generic class set cannot keep
the v1.9.0 contract, because the composer's classes map to distinct Python
exception types such as `ScResolveError` and `ScIncludeError`). The composer
declares seven: Resolve, Include, Validation, Render, Config, Extract and
Notice; beads, reports and ATM declare their own. `Notice` is a class because
v1.9.0 gives it its own outcome (exit 0, the base Python exception, the same
`--json` `class` value); a notice row is a `Warning` or `Info` row of that
class. Adapters key their exit and exception tables by `Class`, so v1.9.0 exit
status and exception types are kept exactly.

**Toolchain, requirement style and identity invariants.**

- `sc-error` inherits the workspace `rust-version` (`rust-version.workspace =
  true`), as every crate here does; it sets no toolchain floor of its own.
- Published manifests that depend on `sc-error` use a caret requirement
  (`sc-error = "0.1"`), not the `=` pin that sc-sha uses. `Class` and `Code`
  identity is by row address, so every consumer in a build must resolve to one
  copy of `sc-error`; an exact pin would let two compatible versions build two
  copies. A breaking change to `sc-error` is then a minor version of it (0.2) until it reaches 1.0, a major one after.
  The manifest writes `sc-error = { path = "crates/sc-error", version = "0.1" }` in the repository's existing style
  (path and version together, as for `sc-sha`); the crate's own manifest sets `version = "0.1.0"`, not `version.workspace`.
- No `Class` or `Code` crosses a `cdylib` or other dynamic boundary: adapters
  send wire strings (`Code::wire()`, `Class::name()`), never the values. The
  wheels are a single extension module with one copy of each crate.
- Adapters never iterate a hashed collection of `Class` or `Code` into output
  (hash order follows addresses and is not stable); output order is the
  declaration order of `ALL` and `CLASSES`.
- Publishing. The crate name `sc-error` is checked on crates.io before the
  first publish; the first publish and the crates.io trusted-publisher setup
  for this repository's workflow are done once, by the release owner, before
  the release that first lists it. `sc-error` versions independently of the
  workspace from the start, at 0.1.0 (Rand 2026-12-19: "I would start sc-error
  version at 0.1.0 and we will align w/ sc-observability when we move"): the
  1.10.0 bump leaves it unchanged and it is its own entry of the release set
  (first in `publish_order`). When it moves to the sc-observability repository
  its version is aligned with that repository's, this repository's manifests
  depend on the published caret requirement, the entry is removed from this
  repository's release manifests, and `sc-error` leaves the release set of
  sc-compose. The move is that repository's work (D6) and is its own change
  here. The repository's release checks (`release_artifacts.py
  verify-version-lockstep`, `verify-version`) require a release-set crate to
  inherit the workspace version unless its `[[crates]]` entry carries an
  explicit `version`, which is then checked against the crate's own
  `Cargo.toml` (Rand 2026-12-19, decision comp-phase-aa.55, option a); the
  `sc-error` entry carries `version = "0.1.0"`. w3_4 makes that change.
- Compile-time placeholder check. `error_codes!` rejects a row at compile time
  (E0080) when a `{identifier}` in its message or hint is not one of its declared
  params, or when a declared param appears in neither text. The scan is
  `fill`'s placeholder rule (`{`, `[A-Za-z_][A-Za-z0-9_]*`, `}`; `{{` and `}}`
  are literal braces; `{}` and text such as `{1,32}` are not placeholders), done by
  `sc_error::__private::placeholders_match`, a `const fn` the macro asserts once per
  row next to `ctor_matches`. It replaces a runtime `<missing:name>` marker as the
  way an undeclared name is found.
- Restored from the first draft's Appendix A (still binding):
  - (P1) `Error` is `{ code: Option<Code>, class, args: Vec<String>, message: String, source: Option<Arc<dyn Error + Send + Sync>>, details: Vec<Arc<dyn Any + Send + Sync>> }`; class is resolved at build, severity is the code's row severity (`Error` when uncoded), and `args` are kept only for `hint()`; the layout is private.
  - (P8) The macro emits bare `pub` items; a `pub` item in a private module that no consumer uses raises `dead_code`, so a test that includes generated items wraps the call in a `mod` (and a shared test helper is declared `pub mod`); the libraries expose `codes` as `pub`, which raises none.
  - (P15) `with_source` replaces the source, it does not append; several causes nest through `with_source(inner_error)`.
  - (P22) Workspace lints apply (`unsafe_code = forbid`, pedantic) and `sc-error` has `#![deny(missing_docs)]`; generated constructors carry `#[allow(clippy::needless_pass_by_value, reason = "generated; callers pass temporaries")]`.
  - (P29) `duplicate_wires` allows a repeated wire only when the later row has `shares_wire`, and reports a flagged row with no earlier row (an orphan).

### D2. Each library declares its errors once with `error_codes!`

Grammar (prototype `macros.rs`):

```text
error_codes! {
    classes { CLASS, CLASS, ... }       // 1+ idents, trailing comma ok
    NAME as ctor(param, ...) [shares WIRE] => CLASS, Severity, "message", "hint"
        [, description = "catalog text"];                  // 0+ rows, each ends with ';'
}
```

```rust
// src/codes.rs, the file holding only the call
sc_error::error_codes! {
    classes { GRAPH }
    BEADS_GRAPH_CYCLE as beads_graph_cycle(node, edge) => GRAPH, Error,
        "graph has a cycle through {node}", "remove the edge {edge}",
        description = "Raised when the pour graph contains a cycle.";
}
```

- `NAME` is the code identifier and its text is the wire string, unless the row
  has `shares WIRE`, which makes `WIRE` the wire string and marks the row a
  declared variant of an earlier row.
- `ctor` is written in the row and must be `NAME` lower-cased, prefix kept
  (`ERR_CONFIG_PARSE as err_config_parse(..)`). `macro_rules!` cannot change
  identifier case and no proc-macro is allowed, so a const assertion makes a
  mismatch a compile error (E0080): the name is derived data, checked not
  generated.
- `param` names are the placeholders and fix the constructor's parameter
  order. Each is `impl Display`, so a wrong argument count is a compile error.
- `CLASS` must be declared in the same call's `classes` block; a class from
  another crate is reached with `with_class` on a constructor result. A const
  assertion per row checks the class name against `CLASSES` (E0080). The check is
  by name: a foreign `Class` with the same name as a declared one passes.
- `Severity` is `Error`, `Warning` or `Info`; `hint` may be `""`.
- `description` is an optional keyed clause, catalog-only, `""` when absent. It
  is not in `CodeRow` and costs nothing at run time. It is keyed so that
  `since` and `deprecated` can follow later without touching old rows (D7).
- The output is bare items at the call site, no wrapper module: a `Class`
  const per class, a `Code` const per row, `ALL`, `CLASSES`, `CATALOG`, and one
  constructor per row. A library calls the macro from `src/codes.rs` and gets
  `crate::codes::X`, `crate::codes::ALL` (never glob-exported). Each class and
  code owns a hidden `static` row inside its const, so identity is one
  address (consts referencing statics).
- `CATALOG` and the `description` clause are part of the crate in wave 1,
  not a later addition; only serialization, files and schema are later (D7).
- The worked expansion is the behavioural twin in `crates/sc-error/tests/hand_expansion.rs`;
  the crate-level rustdoc carries the macro and identity explanation (no `DESIGN.md` ships).

sc-composer, sc-composer-beads and sc-compose-config each have one
`codes.rs` holding only this call. sc-compose-reports and sc-compose-packs
declare no codes and no classes: they already return composer codes in
v1.9.0, so they build errors with sc-composer's constructors (for example
`err_config_parse(..)`) and add context and source. The wire string comes
from the name, so they cannot drift. Codes are prefixed per owner
(`ERR_`/`WARN_`/`INFO_`, `BEADS_`, and `ATM_` in ATM). A test in each adapter
asserts `sc_error::duplicate_wires(&[A::ALL, B::ALL, ..])` is empty over the
lists it links, and `sc_error::uncovered_classes(&TABLE, CLASSES)` is empty
over its outcome table.

`WARN_BEADS_STAGING_CLEANUP` stays a composer row: sc-composer owns it (it is
in the composer's 96 codes and the wheel list), and sc-composer-beads builds
it through the composer's constructor.

**sc-compose-config is in scope (the scope decision above is pending).** Its `ConfigWarning` writes the six
`WARN_CONFIG_*` wire strings (`FILE_UNPARSABLE`, `FILE_UNREADABLE`,
`UNKNOWN_KEY`, `ROOT_MISSING`, `ROOT_NOT_FOLDER`, `INVALID_VALUE`) in a 6-arm
`code()`; sc-composer's `DiagnosticCode` and code table repeat them and the CLI
maps one to the other. Only sc-compose-config produces them (sc-composer
builds `WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY` and
`WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK`, which stay composer rows), and
sc-composer must not depend on sc-compose-config (CLAUDE.md rule 14). So
sc-compose-config declares the six rows in its own `codes.rs` with its own
class `NOTICE` (a distinct `Class` value from the composer's, with the same name, so the
`--json` `class` value is unchanged) and `Warning` severity. `ConfigWarning`
keeps its enum and `Settings.warnings` keeps its type (decision bead
comp-phase-aa.20, closed: option c); only `ConfigWarning::code()` changes, to
return `sc_error::Code`. Sc-composer's six rows and the CLI mapping
(`config_warning_code`) are removed. Because the composer and config each
declare a class, every adapter outcome table covers every linked crate's
`CLASSES`: the CLI and wheel tests assert `uncovered_classes(<table classes>,
<composer CLASSES + beads CLASSES + config CLASSES>)` is empty, so a class
missing from a table is a test failure, not a silent fallback. The wheel's
`DiagnosticCode` class attributes stay built from the composer and config
`ALL` lists, so the 96 names stay. (`ConfigWarning` and `Settings.warnings`
are contract-visible and unchanged apart from `code()`'s return type;
see the boundary map.)

Every library returns `sc_error::Error`; `ComposeError`, `BeadComposeError`,
`ReportsError` and `PackError` become aliases of it. A foreign type takes no
inherent methods or foreign-trait impls, so library-specific accessors
(`recovery_hints()`, `diagnostics()`, JSON serialization) become free
functions or a library-local extension trait, for example
`pub struct ErrorJson<'a>(pub &'a Error)` (a `Serialize` wrapper, not a `Value`: the workspace `serde_json` has no `preserve_order`, so a `Value` would sort `code, message, details, recovery` alphabetically and break byte identity) in sc-composer-beads;
each is named in its bead and listed in CHANGELOG. The sc-composer free functions
are exactly `diagnostics`, `recovery_hints`, `include_chain`, `error_location` and
`error_column`, each taking `&sc_error::Error`; the sc-composer-beads ones are
`error_json` (the `ErrorJson` wrapper) and `error_stage`. No bead uses another
spelling. Families,
`ExtractError`, the report error enums, `BeadErrorClass`, `DiagnosticCode`,
`ALL_CODES`/`CODE_ROWS`, duplicate `*_CODE` consts and every per-variant
`code()`/`spec()`/`recovery()` match are removed. Payloads that are contract
(beads `GraphApplyPartial`, validation diagnostic lists) are typed details; a
detail type is selected by type, so two payloads of one type are wrapped in
distinct newtypes: the Include prototype's `IncludeChain(Vec<PathBuf>)`
detail, read by the free function `sc_composer::include_chain(&Error) ->
&[PathBuf]`, because `ResolveError::attempted_paths` is also a `Vec<PathBuf>`. A row's
`hint` holds a fixed hint with optional `{param}` placeholders; a hint that
depends on structured values (v1.9.0 `RecoveryHintKind::InspectPath {
destination }` and similar) is a `RecoveryHints` detail attached where the
error is built. `Class` and `Code` compare and hash by row address
(`core::ptr::eq`). `fill` never panics: a missing argument renders as a
visible `<missing:name>` marker.

Line counting (consts are the source of truth; fix round 3, R1): every file that
holds an `error_codes!` call (`codes.rs` in each crate) is data-only and is
excluded from sc-lint production counts. The bead that creates the file adds its
path to `sc-lint.toml` `[line_counts.exclusions]` in the same change. The rows
cost no budget line; the constructors' call sites and the code that reads them
do. (The Include prototype measured 11 production lines for 10 rows plus 3
fixed lines per call; with the exclusion those lines are not counted.)

Call sites that do not fit one fixed message per code (revision 2026-12-18,
from the round-2 plan review and the inventories):

- Several messages for one code and one row in v1.9.0: the row's template is
  `{detail}` and the call site passes `fill(CONST, ..)` from its existing
  message constant (`ERR_CONFIG_PARSE` has dozens, `ERR_CONFIG_READ` about 8,
  `ERR_RENDER_WRITE` 10+, `ERR_CONFIG_VARFILE` 5, `ERR_INCLUDE_NOT_FOUND`
  about 10). A row whose message is `{detail}` documents itself with
  `description = "..."`.
- Several rows for one wire in v1.9.0 (beads `BEADS_OUTPUT_PATH_INVALID` at
  `codes.rs:274` and `:283`, `BEADS_GRAPH_CONFLICT` at `:465`): each variant is
  its own row, `VARIANT_NAME as ctor(..) shares WIRE => ..`, with its own
  class, severity, message, hint and catalog text.
- A code chosen at run time: `Error::from_code(code: Code, detail: impl
  Display) -> Error` is the one sanctioned non-constructor entry point. It
  binds only the first declared arg of the row (`{detail}` for the run-time
  rows); a site whose row declares more params (the EXTRACT and VALIDATION
  rows) passes the whole text as `detail` and sets it again with
  `with_message`: `Error::from_code(code, &text).with_message(&text)`. The
  sites are `diagnostics/filesystem.rs` (`filesystem_error_code`),
  `verify.rs:73-79`, `template_edit.rs:60-66`, `renderer.rs:484-496` and the
  extract rows; `required_paths.rs:40-54` and `:103-119` build `Diagnostic`
  values from the row constructors' `message()` instead. One more sanctioned run-time-code site uses `Error::new`
  with the code held in a variable: sc-composer-beads `error.rs:299`
  (`direct_failure`). Elsewhere `Error::new` appears only in sc-error and in the
  `error_codes!` expansion; the wave-2 landing checks grep for it.
- An error v1.9.0 reports with no code (a render error from
  `Renderer::with_delimiters`): `Error::uncoded(class: Class, message: impl
  Display) -> Error`; `code()` returns `None`, the severity is `Error`, the
  hint is empty, and the `--json` `code` field stays absent, as in v1.9.0. No
  wire code is added.
- Location: render location is a `RenderLocation` detail read by free
  functions `error_location(&Error)` and `error_column(&Error)`; a message
  that v1.9.0 rewrites after locating is built located, or set once with
  `Error::with_message(self, message: impl Display) -> Self`.
- `backtrace()` is removed (CHANGELOG); its test is converted to assert the
  source chain through `fields()`.
- `WriteError`, `OutputCheckError` and `InvalidInputValueError` stay as types
  and carry `sc_error::Code` in place of `DiagnosticCode` (CHANGELOG).
- Beads `stage()` becomes `error_stage(&Error) -> Option<BeadStage>`: a per-row
  stage table (`ROW_STAGES`) or, for `BEADS_PROCESS_OUTPUT_LIMIT`, a `BeadStage`
  detail (prototype `f67f1ef5`). `CleanupFailed` becomes the primary error plus a
  private `Cleanup` detail, so code, stage, class, hint and JSON are the primary
  error's with no delegation (`source()` no longer yields the primary error).

**Family class (with_class).** v1.9.0 reports the class of the family that
carries a code, not always the code's own class, and the CLI exit and the
Python exception both follow the family. The inventories found 15 sites in
sc-composer where they differ, 12 of which change exit status or exception
type if the code's class were used. `Error::with_class(self, class)` is set at
exactly these sites, and `class()` returns it before the row's class. The row
keeps its own class, which the catalog, `Code::class()` and every site without
`with_class` use.

| Family class | Code (its class) | Sites |
|---|---|---|
| Config | `ERR_RENDER_WRITE` (Render) | `lint_operations.rs:250` |
| Include | `ERR_CONFIG_READ` (Config) | `include/expansion.rs:351` (run-time code, I/O `InvalidData` only), `:358`, `:368`; `include/fingerprint.rs:38`, `:67`, `:88` |
| Resolve | `ERR_INCLUDE_PERMISSION_DENIED`, `ERR_INCLUDE_FILESYSTEM_LOOP` (Include) | `resolver.rs:123` (run-time code, op `ResolvePath`) |
| Validation | `ERR_CONFIG_PARSE` (Config) | `frontmatter/normalizer.rs:140` |
| Config | `ERR_VAL_OBJECT_SHAPE` (Validation) | `var_file/validate.rs:23` |
| Config | `ERR_RESOLVE_NOT_FOUND` (Resolve) | `verify.rs:79`, `template_edit.rs:23`, `:26` |
| Validation | `ERR_RENDER_JSON_MALFORMED`, `ERR_RENDER_JSON_DEPTH_LIMIT` (Render) | `render_check.rs:39` (the wheel's checked path reads the code's class, as in v1.9.0 `checked_compose_error_to_pyerr`) |
| Render | `ERR_VAL_UNBOUND_VARIABLE` (Validation) | `renderer.rs:464` (v1.9.0 raised it as a render error: exit 2, `ScRenderError`) |

`ExtractError` has no family class (its code's class is its class). The
`ERR_EXTRACT_INVALID_REQUEST` row is declared with class Config, as in v1.9.0.

**Severity per site.** The row severity is the only severity `Error` carries
(amended 2026-12-19, finding comp-phase-aa.87: `with_severity` and the per-error
severity field had no caller). v1.9.0 chooses the severity at the call site for
validation and lint codes (`ERR_VAL_UNDECLARED_TOKEN`, `ERR_VAL_UNBOUND_VARIABLE`,
`ERR_VAL_EXTRA_INPUT`, `ERR_JSON_MODE_CONTRACT`, and the template-lint sites) and
uses one fixed value for the rest (`ERR_VAL_MISSING_FRONTMATTER` is always a
Warning). Those per-site values live on sc-composer's `Diagnostic`, which the
policy sites in `validation/diagnostics.rs` and `template_lint.rs` build with
`Diagnostic::new(severity, code, message)`. `CATALOG` keeps the row severity.

### D3. One outcome table per adapter

- `sc_error::Class` is the only class type; each library declares its classes.
  sc-composer keeps `NOTICE` as a class (WARN_/INFO_ rows): exit 0 and the
  base Python exception, with the same `--json` `class` value as v1.9.0.
- The CLI holds one `CLASS_EXIT: &[(Class, i32)]` in `exit_codes.rs` and
  reads it for every library error; a class missing from the table exits
  with `VALIDATION_OR_RENDER_FAIL` (the v1.9.0 fallback arm of
  `bead_error_exit_code`, kept explicitly). The request-parse override
  `BEADS_GRAPH_ID_INVALID` to exit 3 (`commands/bead.rs:161-166`, registry
  `:239`) is kept as an explicit named exception beside the table. The second
  match in `commands/bead.rs` (`bead_error_exit_code`) is removed. Its test asserts
  `uncovered_classes(CLASS_EXIT classes, composer CLASSES + beads CLASSES +
  config CLASSES)` is empty.
- The compose wheel holds one `CLASS_EXCEPTION` table, covering the composer and config `CLASSES`
  lists (it does not link beads; same assertion). Both `NOTICE` classes have a row in each adapter table
  (`CLASS_EXIT`: exit 0; `CLASS_EXCEPTION`: the base exception), so `uncovered_classes` needs no by-name pin. The beads wheel raises one exception, `BeadComposeError`, and
  has no table. No `error_codes()` function is built (no consumer): the
  wheel's code names are its `DiagnosticCode` class attributes, checked against the
  `.pyi` stub by the existing Rust test `diagnostic_code_stub_matches_the_core_registry`.
  The beads wheel's hand-kept `BEADS_GRAPH_*` list in `__init__.py` is replaced by the
  names found on the built module, with a parity test against its `.pyi` (w2_8a).
- External structural consumers read `Error` through its getters and details,
  not variants: `command_error.rs` (the downcast, the variant match, the
  render `location`/`include_chain`, `OutputCheckError` through the source
  chain), `bindings/python/src/errors.rs`, packs' `RecoveryHint` kind, and
  reports' `Box<RenderError>` and source-chain assertions. Each is converted
  in the bead that owns the file; the boundary map lists them.

### D4. One helper per rule

`sc_error::fill` is the only message formatter; `msg!` and beads `fill!` go. It fills `{identifier}` placeholders only, so the positional `{N}` message templates of the five crates are converted to named placeholders in wave 2 (plan data: `docs/plans/phase-aa/message-templates.md`); `fill` is not extended.
`public_path_display` (sc-composer) is the only verbatim-prefix display rule; it is built on
`lexical_display` (`path_utils.rs`, the rule `display_path` already uses) and beads `paths.rs` calls it.
`to_forward_slash` keeps its own prefix strip because it produces forward-slash text, not a display
path; the Windows test `public_path_display_agrees_with_lexical_display` pins the agreement.

### D5. Contract

Unchanged versus v1.9.0: codes, exit status, `--json` fields, Python exception
types, `recovery` arrays. No wire code is added or renamed. Departure from Hexide rust-python rule 1
(errors as values in Python): the wheels keep raising their v1.9.0 exception
types, because those are shipped contract. Message wording is not contract.
Each library keeps one table test that renders every row from its `params`
and asserts no `<missing:` marker (the prototype's
`every_row_renders_without_a_missing_marker_...`); that test is what catches a
template naming an undeclared placeholder, which compiles.

Fixture reader: paths in captured text are normalised before comparison (the
temp root becomes a placeholder, separators become `/`, and a `\\?\` verbatim
prefix is stripped), so one fixture serves every platform. Named cases
`ERR_INCLUDE_DEPTH` and `ERR_INCLUDE_FILESYSTEM_LOOP` are in the table; the
Include prototype reached them only by unit tests.

Proof: before any conversion, a contract table is captured from the base
build: for every error path a test reaches, (wire code, class, exit status,
`--json` bytes minus message text, Python exception type). After conversion
the same table must match. Test assertions stay unchanged; constructing and
matching sites in tests are converted mechanically, because the variants they
name are removed. The Include prototype did this by hand for seven Include
codes (stdout, stderr and exit status byte-identical before and after).

### D6. Logging through the logger

The CLI logs an error from `Error::fields()` in `observer_impl.rs` until
sc-observability ships `Logger::log_error(&sc_error::Error)`; then the CLI
calls that and its own function is removed. `log_error`, and moving
`sc-error` into the sc-observability repository, are that repository's work
and do not block phase aa.

### D8. Crossing bindings

Each adapter maps `Error` to its exception, error record or `--json` object from `fields()`;
`sc-error` has no serde feature, and a default-off `serde` feature is built when the first serde
consumer adopts it, not in phase aa (Hexide default 17). A `detail` that crosses a binding is
converted by the adapter that knows its type; `Debug` never prints a detail.

### D9. Standard codes, one error document, no uncoded errors (amendment, Rand 2026-12-21)

This amendment applies ADR-HEX-0003 (randlee/hexide#21). Where it conflicts with D3 or D8, it supersedes them.

1. `sc-error` defines generic standard codes with helpers. None of them names anything from sc-compose:
   - internal: `Error::internal`, for a panic caught at an adapter boundary;
   - argument: `Error::argument(name, expected, given)`;
   - I/O: `Error::io(path, source)`, which always carries the path in details. There is no bare `From<std::io::Error>`, so an I/O error always says which path failed.
   - usage: `Error::usage`.
   Each standard code has default text in its catalog row, used when the caller gives none, and also accepts custom message text and details from the caller. The code classifies the failure; the text describes this occurrence. A library therefore does not add a code just to get different wording: a library code that differs from a standard code only in its text is deleted in favour of the standard one.
2. `Error::uncoded` is removed. Every error carries a code.
2a. Errors are read by agents, so every error gives corrective direction:
   - Every code, standard and library alike, has a non-empty default hint in its catalog row that says what to change.
   - The helpers take structured details that let an agent act without parsing text: the argument name, the expected and given values, the path, the location, the allowed values.
   - A caller may add hints specific to the occurrence.
   - `Error::to_json` always emits the code, the message, the details and the hints.
   - A catalog check fails the build when a row has an empty hint.
3. `sc-error` owns the one serialised form of an error, `Error::to_json`, and stays free of dependencies. The CLI `--json` error, the Python value and any HTTP body emit that same document for the same failure. No adapter formats, rewords or reclassifies an error.
4. Python bindings return `T | ScError` and raise no exception for a library failure. `ScError` exposes the error unchanged. The class-to-exception tables and the per-class exception types are removed.
4a. No surface reduces error information. Every field the library produces reaches every surface (CLI, binding, HTTP) unchanged: the code, the message, the details, the hints, the locations and the whole cause chain. A test feeds one failure that fills every field and asserts that each surface emits all of it.
4b. `sc-error` is the reference implementation of this pattern for every product that adopts it. It ships:
   - a versioned JSON schema for the error document, so any language reads and writes the same data and libraries interoperate;
   - documentation and an example showing the path from library to CLI, to Python and to HTTP;
   - a conformance test that other adapters reuse.
4c. Every surface is covered by 4a, including the beads receipts: `BeadDiagnostic` carries the full error document, and its four legacy keys are a projection of it. Each wheel has its own `ScError` class with the same fields. Boundary rule 13 forbids a shared crate, so the duplication is accepted. `sc-error` has its own catalog base file, `docs/errors/sc-error.errors.json` (D7).
4d. The sc-sha bindings are outside D9, because sc-sha does not depend on sc-error (boundary rule 8).
5. Every adapter that depends on sc-error catches a panic at its boundary and returns it as the internal standard code.
6. A class override (`with_class`) is used only where no standard or library code fits, and each remaining override is listed here. The remaining overrides are `render_check.rs:38`, `renderer.rs:470`, `resolver.rs:142`, `var_file/validate.rs:19`, `include/expansion.rs:352` and `include/fingerprint.rs:83` (crates/sc-composer/src; the last two keep `ERR_CONFIG_READ` in class INCLUDE for a user's include target, per ADR-0026 D12). The removed Python exception types are `ScComposeError`'s five subclasses (`ScRenderError`, `ScValidationError`, `ScResolveError`, `ScIncludeError`, `ScConfigError`). `ScComposeError` itself is replaced by the returned `ScError` value.
7. Wire names that change under this amendment ship in one breaking release, with a CHANGELOG entry. Consumers named for a matching change: atm-bd.

### D10. sc-error 0.2 (amendment, 2026-12-24)

Reviewed by the reporting team of #1303 to #1310; version and dependencies decided by Rand. Where it conflicts with
D1, D2 or D7, it supersedes them. The signatures, grammar and examples are in
[the phase-ad design](../plans/phase-ad/design.md).

1. **Version.** `sc-error` 0.2.0. It is not 1.0. Within 0.2.x releases only add; a later 0.3 may break, and the changelog
   names each change.
2. **No allocation (D1).** The message is built when it is read. An error with up to two typed parameters and nothing
   attached does not allocate, and `Error` is at most 64 bytes on 64-bit targets. `message()` returns a `Cow`.
3. **Typed parameters (D2).** A parameter may name `i32`, `i64`, `u32`, `u64`, `usize`, `f64`, `bool`, `str` or `ulid` without
   quotes. Its value also appears under its name in `details`. Quoted labels stay documentation only.
4. **Identity (D1).** Codes are equal when their wire text is equal, and classes when their name is equal. The address
   no longer decides. `Code::same_row` tells a `shares` row from its base; `conflicting_classes` reports one class name
   with different meanings.
5. **Wire text (D2, D7).** A `wire "TEXT"` clause sets it. It may have segments joined by `.`, and each starts with a
   letter.
6. **Groups (D2).** `error_group!` declares an enum over codes of any crates, for exhaustive matching.
7. **Rows (D1).** Row structs and the constructors that take them are no longer public API; `error_codes!` is the way to declare
   a row.
8. **Minimum Rust version.** 1.94.1, the version atm-core builds with. See ADR-0027 D7.
9. **Tests.** `allocation-counter` is approved as a development dependency, because this workspace forbids `unsafe`.

### D11. A generator, and compile errors instead of panics (amendment, 2026-12-25)

Rand, 2026-12-25: "hexide designs are written panic free when possible. we should aim for compile errors, not panics. I thought
we would build macro generator for this critical function (sc-error)." Where it conflicts with D1, D2 or D10, it supersedes
them. The syntax, rules and measurements are in [the phase-ae design](../plans/phase-ae/design.md).

1. **Generator.** `error_codes!` is a procedural macro in a new crate, `sc-error-macros`, which depends on nothing outside
   the Rust toolchain. `sc-error` depends on it and on nothing else. Users depend on `sc-error` only. The two are
   released together.
   Cargo may pair a newer generator of the same 0.x line with an older `sc-error`. So a generator release must work with
   every published `sc-error` of that line. If it needs a new `__private` item, both crates move to the next 0.x version.
2. **One declaration (D2).** A row is `NAME(params) => ...`. The constructor name is generated, so `as ctor` is gone.
3. **Enum.** `enum Name;` in the declaration generates an enum with one variant per row and the row's parameters as fields. It
   is `Copy` and cannot allocate. `?` converts it to `Error`, and `Name::of(&error)` reads it back.
4. **No allocation (D10.2).** `#[no_alloc]` on the enum makes a row whose `Error` would allocate a compile error.
5. **No deliberate panic.** The debug check that a message does not repeat its source is removed. A rule that can be checked at
   compile time is a compile error at the wrong token.
6. **No missing values.** `Error::new` is no longer public API, because it accepts values that do not match the row.
   `Error::from_code(code, message)` takes the complete message instead of one value, and leaves out a hint that needs
   values.
7. **Hints can be empty (2026-12-25).** A document's `hints` is `[]` when the row has no hint, or when a code chosen at run time
   has a hint that needs values. An empty text is never written, whatever its source; D9 item 2a still
   requires a hint on every sc-compose row. Every way to build an error has a sample document that is
   checked against the published schema.
8. **Values for programs only (2026-12-25).** `#[detail]` before a typed parameter stores the value and gives it to the details
   and to `Name::of`. The message and the hint must not show it. Every other parameter must be in the message or the hint.
   The catalog lists it with the other parameters.
   See [the phase-af design](../plans/phase-af/design.md).

### D12. sc-error has its own repository (amendment, 2026-12-27)

Rand, 2026-12-27: "I created https://github.com/randlee/sc-error to move the 2 sc-error crates so they can be independently
published." Where it conflicts with D1, D6, D7 or D11, it supersedes them.

1. `sc-error` and `sc-error-macros` are developed in and published from randlee/sc-error, starting with 0.2.1. They do not move
   to sc-observability. `Logger::log_error` (D6) can still be built there; it then depends on the published `sc-error`.
2. The design rules of the two crates are in that repository, in `docs/adrs/0001-sc-error-design.md`. For the crates themselves
   that record replaces D1, D2, D7 (catalog format and schema) and D9 to D11. This record keeps their history and the rules for
   sc-compose: D3 to D5, D8, D9 items 2a, 4a and 4c to 7, and the catalog and overlay files of D7.
3. sc-compose uses the published crate with a caret requirement. Its release list no longer holds the two crates (issue #1360).
4. `docs/errors/sc-error.errors.json` stays here. It is written from the linked version.

## Prototype gate

Settled by the prototypes (sc-error `f15ee556 356958b0 699cd4e7 2decea00`, 474 production lines by sc-lint 0.8.9, 548 with the compile-time placeholder check of D1;
Include family `f7dd164c 8fca2307 4de217bb`, -2.0 lines per site, CLI output byte-identical over 7
Include codes). `sc-error` lands first as its own contract bead (wave 1): its API
is settled by measurement, nothing depends on it yet, and every later bead needs
it. Line counts are reported, not a stop condition (Rand, 2026-12-18); each
`plan.toml` cap is a hard limit and a breach is a wave-end finding. sc-compose
crates are counted per crate with sc-lint 0.8.9, the files the change deletes or
replaces counting as production before and after; `sc-error` is counted on its
own (it leaves this repository, D1).

Go for waves 2-3: `cargo test --workspace` and the real-bd suite (bd 1.3.4) pass;
the contract table (D5) matches; `sc-error` names nothing from any one repo
(ANC-009). No-go: the phase stops after wave 1 and the failure is reported;
`sc-error` stays as an unused crate.

### D7. Error catalog for documentation

Agreed with doc-lead@docli, 2026-12-18. docli will read these catalogs and
merge overlays in its Phase F (new docli work; today docli reads
`error_codes` only inside a CLI model). docli maps `code` to `code`,
`message` to `meaning` with `description` as the long-form body, and
`exit_status` to `exit_code`; the catalog keeps its own field names.

- **Source.** `error_codes!` emits a `CATALOG` constant per crate (`Catalog`,
  D1). It writes no files during compilation and has no serde: the consumer
  serializes. `crate_name` and `version` come from `env!("CARGO_PKG_*")` at
  the call site and `module` from `module_path!()`. `CATALOG.errors` holds one
  `CatalogEntry { code: Code, module, description }` per row; the consumer reads
  wire (`code.wire()`), class, severity, message, hint, placeholders (`params()`)
  and `shares_wire` through the `Code` getters, so no fact is written twice.
  `CATALOG.classes` is `CLASSES`. A row with `shares WIRE` appears with the same
  wire and `shares_wire() == true`; the consumer groups on it (one base row per
  code).
- **Files.** One committed file per crate, `docs/errors/<crate>.errors.json`,
  and one overlay file per adapter, keyed by code, generated from the class tables
  (`CLASS_EXIT`, `CLASS_EXCEPTION`); codes raised at a `with_class` site have no overlay
  value (listed once as `CLASS_OVERRIDDEN`, written to the overlay's `omitted` list), and the
  CLI overlay test also pins the 15 `with_class` sites of D2. A snapshot test serializes
  `CATALOG`; it regenerates the file only under an explicit command or
  environment variable and otherwise fails on any diff (the same pattern as
  sc-runtime#436 for OpenAPI). `<cli> errors --json` may print the same data; a CLI command added for it
  carries the obligations of any new command (FR-22, FR-26, FR-31) and is its own bead.
- **Base fields** (per crate): `schema: "sc-error/catalog/1"`, crate,
  version, classes `[{name, description}]`, and errors `[{code, crate,
  module, class, severity, message, placeholders: [{name, type?,
  description?}], hint, description (markdown), since, deprecated?}]`.
  Built in phase aa: everything `CatalogEntry` and the `Code` getters hold (class names only,
  placeholder names only, `description`). `since`, `deprecated`, class
  descriptions and placeholder types and descriptions are not built; each is
  an additive optional key later and stays at `/1` (D2).
- **Overlay fields** (per adapter, keyed by code): `exit_status` (CLI) and `python_exception`
  (wheels). Links back to commands, routes or tools (`raised_by`) are not built in phase aa; each
  is an additive key later and stays at `/1`.
- **Uniqueness.** A wire code is unique across the whole catalog namespace,
  which is every crate that can reach one consumer; owner prefixes (`ERR_`,
  `BEADS_`, `ATM_`) keep it, and `duplicate_wires` checks it in each adapter
  (a declared `shares WIRE` variant is the only allowed repeat; the catalog
  carries both rows with the same `code`). docli rejects a
  code in two base files, or an overlay field that disagrees with its base, as
  `DOCLI.INPUT_INVALID`.
- **Schema.** `schemas/catalog-1.json` ships with `sc-error` and is the
  contract docli validates against: `severity` is a closed enum
  (`error`, `warning`, `info`) and required fields are marked explicitly. A
  fixture catalog and overlay in `sc-error`'s tests double as docli's golden
  input. Adding an
  optional field stays at `/1`; removing or renaming a field, or changing a
  type, is `/2`. docli reads the current and previous major version and keeps
  unknown keys.

## Consequences

- Adding an error is one row plus its call site. No enum, match or stub edit.
- ATM can depend on `sc-error` and receive sc-composer errors as its own error
  type, with no conversion layer.
- CLAUDE.md gains a boundary rule: `sc-error` depends on nothing in this repo;
  any crate may depend on it (rule 17, present).
- The net reduction is measured by the prototypes, including `sc-error`'s
  own lines. Files holding `error_codes!` calls are excluded data (D2); the
  `plan.toml` caps are measured with that exclusion.
- Removed public types (families, report error enums, `BeadErrorClass`,
  `DiagnosticCode`) and `ConfigWarning::code()`'s changed return type break library callers: one
  CHANGELOG line each. The repo releases them as a minor bump, 1.9.0 to
  1.10.0 (Rand, 2026-12-18); no crate takes a major bump.
- The `sc-error` workspace dependency is a caret requirement on its own
  version, `0.1` (D1), not an exact pin; the 1.10.0 version bump leaves
  `sc-error` at 0.1.0 and its dependency line unchanged unless `sc-error`'s own
  version changes.
- The baseline records that state the old error shape are amended in this
  phase, not after it (boundary map, section 6).
