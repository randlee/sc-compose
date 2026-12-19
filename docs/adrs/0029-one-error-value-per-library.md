# ADR-0029: One Error Value per Library, Driven by a Constant Code Table

## Status

Proposed (2026-12-18, arch-comp). Awaiting Rand's approval. Supersedes
ADR-0028 D1-D3 where they differ. Implementation: phase aa, after the
prototype gate in wave 1 passes.

## Approval provenance

| Decision | Words (Rand) |
|---|---|
| Reduce through architecture, not dedupe | 2026-12-15: "you are trying to remove code without making architecture more efficient" |
| Scope of this proposal | 2026-12-18: "an efficient design proposal that will have maximum impact w/ respect to code maintainence and consistent error handling following https://github.com/randlee/hexide principals" |
| Error text is excluded constant data | 2026-12-14 (ADR-0028): "With move to const error/messages (which are excluded)" |

## Context

Measured at develop `bfcfa8e2` (grep and file counts, production lines only;
the after column is an estimate until the wave-1 prototype measures it):

| Crate | Error types today | Error code lines now | Estimate after |
|---|---|---|---|
| sc-composer | `ComposeError` over 5 families, `ExtractError`, 6 smaller types; 96 codes | ~2,206 | ~900 |
| sc-composer-beads | `BeadComposeError` (48 variants, 48-arm `spec()`), `BeadErrorClass`, own `fill!` | ~1,319 | ~500 |
| sc-compose-reports | 12 types, ~44 variants, no codes | ~250 | ~150 |
| sc-compose-packs | `PackError`, `pack_error!` | ~60 | ~40 |
| sc-compose (CLI) | `CommandError`; two class-to-exit matches | ~200 | ~80 |
| bindings/python | 3 class matches; 96 hand-kept code names in `.pyi` | ~340 | ~150 |
| sc-composer-beads-python | mapping fn; 16 + 15 hand-kept names | ~120 | ~60 |
| **Total** | | **~4,250** | **~1,900** |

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

Hexide defaults 1 (one source of truth), 2 (errors are values: one error type
per library surface with stable ids) and 6 (data over code).

### D1. A code is a constant row, not a variant

Each library (sc-composer, sc-composer-beads, sc-compose-reports,
sc-compose-packs) has one data-only `codes.rs`:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Code(u16);                       // in sc-composer, shared

pub struct CodeRow { pub wire: &'static str, pub class: ErrorClass,
                     pub message: &'static str, pub hint: &'static str }

pub const ERR_CONFIG_READ: Code = Code(0);  // in each library's codes.rs
pub const ROWS: &[CodeRow] = &[ CodeRow { wire: "ERR_CONFIG_READ",
    class: ErrorClass::Config, message: "cannot read {0}: {1}", hint: "..." }, ];
```

`codes.rs` holds only `const`, `static` and `use` items, so it stays in
`sc-lint.toml` `[line_counts.exclusions]`. The wire spelling, class, message
and hint of a code are written once, in one row. `Code` is matchable as a
constant pattern. Each library's id range is fixed in its `codes.rs` header.

### D2. One error value per library

```rust
pub struct Error { code: Code, args: Vec<String>, source: Option<Box<dyn
    std::error::Error + Send + Sync>>, detail: Option<Detail> }
impl Error { pub fn new(code: Code, args: impl IntoArgs) -> Self;
    pub fn with_source(self, e: impl Into<Box<..>>) -> Self;
    pub fn code(&self) -> Code; pub fn class(&self) -> ErrorClass;
    pub fn message(&self) -> String; pub fn hint(&self) -> &'static str; }
```

The generic `Error` and its accessors live once in sc-composer; each library
re-exports it under its existing public name (`ComposeError`,
`BeadComposeError`, `ReportsError`, `PackError`). `Detail` is a typed enum and
holds only payloads that are contract (for example beads `GraphApplyPartial`,
validation diagnostics lists). Families, `ExtractError`, the 12 report types,
`BeadErrorClass` and every per-variant `code()`/`spec()`/`recovery()` match
are removed. `?` conversion of foreign errors goes through one
`Error::new(code, ..).with_source(e)` at the call site that knows the code.

### D3. One outcome table per adapter

- `ErrorClass` (sc-composer) is the only class enum. Beads uses it.
- The CLI holds one `CLASS_EXIT: &[(ErrorClass, i32)]` in `exit_codes.rs` and
  reads it for every library error. The second match in `commands/bead.rs` is
  removed.
- Each wheel holds one `CLASS_EXCEPTION` table. Each wheel exports
  `error_codes()` built from `ROWS`; the `.pyi` code names are checked against
  it by a test in the existing Python test job (Hexide rust-python rule 12).
  The hand-kept `__init__.py` list goes.

### D4. One helper per rule

`fill` (sc-composer) is the only message formatter; beads `fill!` goes.
`public_path_display` (sc-composer) is the only verbatim-prefix rule; beads
`paths.rs` calls it.

### D5. Contract

Unchanged versus v1.9.0: codes, exit status, `--json` fields, Python exception
types. Reports gains `REPORT_*` codes; that is additive (new `code` field
values only where an error had none). Departure from Hexide rust-python rule 1
(errors as values in Python): the wheels keep raising their v1.9.0 exception
types, because those are shipped contract. Message wording is not contract;
each library keeps one table test that renders every row.

## Prototype gate (before any implementation wave)

Wave 1 converts sc-composer-beads on a `proto/` branch: `Code`, `ROWS`,
`Error`, one `Detail`. Measured with sc-lint 0.8.9 against develop.

- Go: beads production lines fall by at least 500, `cargo test --workspace`
  and the real-bd suite (pinned bd) pass, contract tests unchanged.
- No-go: the phase stops after wave 1 and this ADR is withdrawn.

## Consequences

- Adding an error is one row plus its call site. No enum, match or stub edit.
- About 2,300 production lines are expected to go (to be measured by the
  prototype). Row text moves into excluded data files; counts are reported
  with and without exclusions.
- Removed public types (families, report error enums, `BeadErrorClass`) are
  breaking for library callers: one CHANGELOG line each. Per prior ruling,
  sc-composer-beads takes no major bump; sc-composer API breaks need Rand's
  call on the version.
