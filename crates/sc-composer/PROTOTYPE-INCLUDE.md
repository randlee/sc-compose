# Phase aa prototype: the Include family on `sc_error`

Scratch measurement, not a PR. Base `080332a8` (adds `crates/sc-error`), branch
`scratch/phase-aa-composer-include`. All counts are `sc-lint 0.8.9 lint line-counts`
production lines unless marked "raw" (`git diff --numstat`).

## What was converted

* `IncludeError` is removed. `ComposeError::Include(sc_error::Error)` replaces
  `Include(IncludeError)`.
* `crates/sc-composer/src/error_codes.rs` declares 7 classes and 10 rows:
  `ERR_RESOLVE_NOT_FOUND`, `ERR_INCLUDE_{ESCAPE,NOT_FOUND,PERMISSION_DENIED,IS_A_DIRECTORY,
  FILESYSTEM_LOOP,CYCLE,DEPTH,DYNAMIC_UNRESOLVED}` and `ERR_CONFIG_READ`.
  (`ERR_RESOLVE_NOT_FOUND` is there because `filesystem_failure` chooses it at run time.)
* 12 construction sites: `expansion.rs` 6, `path.rs` 2, `fingerprint.rs` 4.
* `filesystem_failure` returns `(sc_error::Code, String)`; the resolver site bridges back to
  `DiagnosticCode` for `ResolveError` (still unconverted).
* The Include typed payload is `IncludeChain(Vec<PathBuf>)`, a `pub(crate)` newtype read by the
  free function `sc_composer::include_chain(&sc_error::Error) -> &[PathBuf]`. A newtype, not a
  bare `Vec<PathBuf>`, because `ResolveError::attempted_paths` is also `Vec<PathBuf>` and
  `Error::detail::<T>` selects by type.

### Why `ComposeError::Include(sc_error::Error)`

The full conversion makes `ComposeError` an alias of `sc_error::Error` (ADR-0029 D2), so no
variant exists there. An Include-only slice needs a transitional variant. With
`#[from] sc_error::Error` and `#[error(transparent)]` the sites read exactly as they will in the
full conversion (`?`, `.into()`, `codes::err_x(..)`); only the 5 `.into()` calls at
`expansion.rs` sites vanish later. `transparent` forwards `source()`, so the existing
"transparent families preserve the underlying source type" test passes unchanged. `#[from]` is
only unambiguous while Include is the only family on `sc_error::Error`; it is deleted with the
variant.

### Prototype-only bridge (removed when the other families convert)

`DiagnosticCode`, `ErrorClass`, `ResolveError` and the other four families still exist, so:

* `error::diagnostic_code(Code) -> DiagnosticCode` (wire-string lookup) and
  `error::error_class(Class) -> ErrorClass` (name match) live in `error/include.rs`;
* `ComposeError::{code,class,message,diagnostics}` and `preflight.rs` call them for the Include
  arm, so **the CLI, reports, packs, beads and every other consumer compile and behave unchanged**.

## Verification

| Check | Result |
|---|---|
| `cargo test --workspace` | exit 0; 1875 passed, 0 failed, 41 ignored (the ignored tests are existing `#[ignore]`s) |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo fmt --all --check` | clean |
| `just lint "" windows` | exit 0, `lint.ci.consumer: pass (15 steps)`, incl. `line-counts`, `sc-boundary`, `check-xwin`, `clippy-xwin` |
| Python wheel (`maturin develop`, `pytest bindings/python/tests`) | 165 passed (incl. every `ScIncludeError` assertion) |
| CLI contract, before vs after (base binary vs this branch) | `render --json` and `validate --json` over 7 Include codes (`NOT_FOUND`, `IS_A_DIRECTORY`, `CYCLE`, `ESCAPE`, `PERMISSION_DENIED`, `DYNAMIC_UNRESOLVED`, and `ERR_CONFIG_READ` from a non-UTF-8 include): stdout, stderr and exit status byte-identical (exit 2). `ERR_INCLUDE_DEPTH` and `ERR_INCLUDE_FILESYSTEM_LOOP` are covered only by the existing unit tests (the depth case needs a chain deeper than the default limit; not built). |

What was not independently verified: `ERR_INCLUDE_DEPTH` and `ERR_INCLUDE_FILESYSTEM_LOOP` through
the CLI binary; Windows runtime behavior (only `check-xwin`/`clippy-xwin` compile checks ran);
the contract table of ADR-0029 D5 was not built as a data file, the comparison above is the
manual equivalent for Include only.

Test edits (assertions unchanged, only how errors are built or matched): `include.rs` 16
`assert_eq!(error.code(), DiagnosticCode::ErrInclude*)` lines became
`Some(codes::ERR_INCLUDE_*)` plus 1 import; `error.rs` tests 3 constructors and 1
`include_chain` call; `d12_binary_target_test.rs` 1 line. Two `messages_tests.rs` table rows
(cycle, depth message constants) were deleted with their constants; the covering test is
`error::tests::single_message_rows_keep_their_v190_wording`. One test added:
`every_declared_code_renders_and_keeps_its_v190_wire_and_class` (D5 table test; also pins the
bridge to the v1.9.0 class table).

## 1. Line counts (sc-lint 0.8.9, production)

Only `sc-composer` changed production lines. `sc-error` is 432 before and after (counted
outside the repo per ADR).

| Crate | Before (`080332a8`) | After | Delta |
|---|---|---|---|
| sc-composer | 12440 | 12452 | **+12** |
| sc-compose (CLI) | 5120 | 5120 | 0 |
| python (`bindings/python`) | 2615 | 2615 | 0 (1 line edited) |
| sc-compose-reports / -packs / -config | 2352 / 632 / 672 | same | 0 |
| sc-composer-beads, beads-python, sc-sha* | unchanged | unchanged | 0 |
| sc-error | 432 | 432 | 0 |

sc-composer test lines: +21 (new table and wording tests, converted constructors).

Per file (production):

| File | Before | After | Delta | Note |
|---|---|---|---|---|
| `error_codes.rs` (new) | 0 | 14 | +14 | 7 classes (1 line), 10 rows (11 lines), call wrapper 2 |
| `error/include.rs` | 25 | 28 | +3 | `IncludeError` (25) replaced by detail type, attach helper, accessor (about 9) and the bridge (about 17) |
| `error.rs` | 69 | 74 | +5 | `Cow` ripple (4) plus 1 `pub(crate) use` line |
| `error/diagnostics.rs` | 47 | 54 | +7 | Include arm +2 (bridge), `to_owned` for `Cow` +3, rustfmt wraps +2 |
| `include/expansion.rs` | 323 | 308 | -15 | 6 sites |
| `include/fingerprint.rs` | 101 | 94 | -7 | 4 sites |
| `include/path.rs` | 55 | 54 | -1 | 2 sites |
| `resolver.rs` | 270 | 274 | +4 | bridge call wraps one line into five |
| `lib.rs` | 160 | 162 | +2 | `mod error_codes; pub use codes` |
| `diagnostics/filesystem.rs`, `preflight.rs`, `messages.rs` | | | 0 | 9 and 2 lines edited in place; 2 excluded constants deleted |
| **Total** | | | **+12** | |

Of the +12: about 24 lines are the bridge (17 in `error/include.rs`, 2 in `diagnostics.rs`, 4 in
`resolver.rs`, 1 `pub(crate) use`) and 7 are the `Cow` ripple from `Error::message()` returning
`String` (item 4.1). Neither exists in the full conversion, so the Include family alone is about
**-19 production lines** in its final shape (estimate by subtraction, not measured). The family
does not pay for itself in the table-versus-sites arithmetic; the reduction comes from deleting
shared infrastructure (`error/core.rs` 81 lines and its macro, `DiagnosticCode`/`ErrorClass`,
`CODE_ROWS`) once, which an Include-only slice cannot show.

Excluded files moved too: `messages.rs` lost 2 excluded constant lines; `code_table.rs`
(excluded) is untouched because `DiagnosticCode` still exists. Rows are **counted** lines, the
excluded constants they replace are not (see 5).

## 2. Lines changed per code, per site, per consumer

Raw `git diff --numstat` (added/removed):

| File | + | - |
|---|---|---|
| `error_codes.rs` | 16 | 0 |
| `error/include.rs` | 32 | 25 |
| `error.rs` (prod + tests) | 44 | 26 |
| `error/diagnostics.rs` | 11 | 4 |
| `include/expansion.rs` | 17 | 32 |
| `include/fingerprint.rs` | 16 | 23 |
| `include/path.rs` | 14 | 15 |
| `diagnostics/filesystem.rs` | 9 | 9 |
| `resolver.rs`, `preflight.rs`, `lib.rs`, `messages*.rs` | 13 | 11 |
| `include.rs` + `d12_binary_target_test.rs` (tests) | 19 | 19 |
| `Cargo.toml` x2, `boundaries/sc-composer/public-facade.toml` | 3 | 1 |
| `bindings/python/src/errors.rs` | 1 | 1 |

Per code (one row each): 11 production lines for 10 rows (1 wraps), plus 3 fixed lines per
`error_codes!` call (open, `classes`, close). 5 of 10 rows exceed 100 columns on one line
(longest 125); `rustfmt` does not format macro bodies, so nothing wraps them. At a 100-column
discipline the rows cost about 1.5 lines each.

Per site (12 sites, files that hold only sites, net sc-lint delta -23 including import lines):

| Site shape | Before | After | Net | Sites |
|---|---|---|---|---|
| fixed-message code with params (`DEPTH`, `CYCLE`) | 6 | 1 and 3 | -5, -3 | 2 |
| fixed message, no params (`DYNAMIC_UNRESOLVED`) | 6 | 1 | -5 | 1 |
| `fill(CONST, ..)` into a `{detail}` row, no class override (`ESCAPE`) | 5 | 4 to 5 | -1 to 0 | 2 |
| `fill(CONST, ..)` into `ERR_CONFIG_READ` (needs `.with_class(INCLUDE)`) | 4 to 5 | 4 | 0 | 5 |
| run-time code (`from_code`) with `.with_class(INCLUDE)` and `.with_source` | 1 to 3 | 3 to 4 | +1 to +2 | 2 |

Average **-2.0 lines per site** (-23 over 12; imports included, so about -1.5 on the call
alone). A site shrinks by 1 (the `DiagnosticCode::X` argument) plus 1 (the chain argument
becomes a wrapper call or disappears when empty), and grows by 1 per `.with_class`.

Per external consumer (measured here, Include only):

| Consumer | Edit | Lines |
|---|---|---|
| `bindings/python/src/errors.rs:113` | `error.message()` to `&error.message()` (only because of `Cow`) | 1 edited, 0 net |
| `crates/sc-compose` (`command_error.rs` etc.) | none: reads `ComposeError::{class,code,message,diagnostics}` | 0 |
| `sc-compose-reports`, `-packs`, `-config`, `sc-composer-beads*` | none | 0 |
| `boundaries/sc-composer/public-facade.toml` | `sc-error` added to `allowed_dependencies` (sc-boundary rule `SCB-DEPENDENCY-001` fails otherwise) | 1 edited |
| `Cargo.toml` (workspace dep), `crates/sc-composer/Cargo.toml` | dependency lines | 2 added |

Nothing external matched on `IncludeError` or `ComposeError::Include`: `rg` found only
`sc-composer` itself and the doc table in `tests/error_class_contract.rs` (a registry string, not
a type). The per-consumer cost of the **full** conversion (the CLI `CLASS_EXIT` table, wheel
`CLASS_EXCEPTION`, `RecoveryHint` and `Box<RenderError>` readers) is not measurable from an
Include-only slice because the bridge hides the type change; it must come from the inventory.

## 3. How each hard case was handled

| Case | Handling | Cost |
|---|---|---|
| Family class != code class (`ERR_CONFIG_READ` raised by include expansion, 5 static sites + the `filesystem_failure` `InvalidData` path) | `.with_class(codes::INCLUDE)` at the site; `Error::class()` returns it, `error_class()` maps it to the v1.9.0 `ErrorClass::Include`. CLI exit and Python exception are keyed by that class, so they match (CLI check above). | +1 line per site, 7 sites |
| Run-time chosen code (`filesystem_failure`) | Returns `(sc_error::Code, String)`; the Include site builds `Error::from_code(code, message)`; the resolver site converts the same code to `DiagnosticCode` (bridge). `filesystem_error_code` stayed a `const fn` returning row consts, which compiles. | 0 net in `filesystem.rs`; resolver +4 (bridge) |
| Multi-message codes (`ESCAPE` 2 messages, `CONFIG_READ` 6, the 4 filesystem rows 3 each) | Row template `{detail}`; the site passes `crate::fill(CONST, ..)` from the existing excluded constant. Single-message codes (`CYCLE`, `DEPTH`, `DYNAMIC_UNRESOLVED`) became real templates and their constants were deleted. | 7 of 10 rows have a message of `{detail}` (see 4.3) |
| Severity per site | All Include codes are `Error`; `Diagnostic` still gets the literal `DiagnosticSeverity::Error` (byte-identical). Severity chosen per call site elsewhere (validation, lint) is not exercised here. | none; open for the other families |
| Location / detail data | `IncludeChain` typed detail, one slot. The chain is attached by `include_error(error, &chain)`; sites with no chain attach nothing and `include_chain()` returns `&[]`. | 9 lines (type, helper, accessor) |
| Source chains | `with_source(io::Error / FromUtf8Error)` per site, unchanged. `thiserror` `transparent` plus `#[from]` forwards `ComposeError::source()` to the attached cause; the existing downcast test passes untouched. `Display` prints the message only, so `append_source_chain` behavior is unchanged. | 0 |
| `backtrace()` | Removed with `IncludeError` (no external caller; the only user was a `RenderError` test, untouched). | 0 |

## 4. Problems with the `sc-error` API (and the minimal change)

1. **`Error::message()` returns `String`.** `ComposeError::message(&self) -> &str` cannot borrow
   from it, so it became `Cow<'_, str>`: 7 production lines in `error.rs`/`diagnostics.rs`
   and one edit in the Python wheel. In the full conversion the type disappears, but every other
   `message()` caller that expects `&str` (CLI JSON, wheel, reports) will have the same ripple.
   Minimal change: render the message once in `Error::new` and store it (`message: String`
   always set; `with_message` replaces it), so `message(&self) -> &str`. The args are already
   stringified at `new`, so this adds one allocation per error and removes the per-call render.
2. **One detail slot.** `with_detail` replaces. Include needs only the chain, but D2 also puts
   `RecoveryHints`, validation diagnostics and render location on errors that may carry a chain;
   a second detail silently drops the first. Not hit here. Minimal change: keep one slot but
   document it, or make `with_detail` keyed by type (`Vec<(TypeId, Arc<dyn Any>)>`); the second
   costs about 6 lines in `sc-error`.
3. **Multi-message rows have no catalog text.** 7 of 10 rows use `{detail}`, so
   `CATALOG`/D7 would publish the message `{detail}` for them. Minimal change: let a row carry an
   optional catalog-only description (already planned as the `description` row attribute), or
   allow `error_codes!` rows to list several templates. Until then the docs for multi-message
   codes are empty.
4. **Macro emits `pub mod codes`.** A file holding only the call becomes `crate::codes::codes`.
   Used `error_codes.rs` plus `pub use error_codes::codes;` (2 lines, `lib.rs`). Minimal change: the
   macro should emit bare items, or take a module name (`error_codes! { mod codes; .. }`).
5. **Constructor name written twice.** `ERR_INCLUDE_PERMISSION_DENIED as
   err_include_permission_denied(detail)` repeats 29 characters; this is the reason 5 of 10
   rows pass 100 columns. `macro_rules!` cannot lowercase, so no change is possible without a
   proc macro; accept 1.5 lines per row, or let rows omit `as ctor` and call
   `Error::new(codes::X, &[..])` for `{detail}` rows.
6. **`Class` and `Code` cannot be matched.** They compare by address, so `match` on them and
   `const` patterns do not compile; the bridge matched `class.name()` strings and a CLI
   `CLASS_EXIT` will be a linear `&[(Class, i32)]` lookup. Acceptable, but the exhaustiveness
   check that `match ErrorClass` gives today (a new class fails to compile in the CLI and the
   wheel) is lost. Minimal change: a test per adapter that every `codes::CLASSES` entry has a
   table row (ADR D3 implies this; not yet specified).
7. **No wire-to-`Code` lookup.** The bridge scans `DiagnosticCode::ALL`; the reverse (wire
   string to `Code`) does not exist for adapters reading JSON. Not needed in the final shape.
8. **Positive findings (no change needed):** `Code`/`Class` implement `Debug` and `Eq`, so
   `assert_eq!(error.code(), Some(codes::X))` is a drop-in test edit; `codes::*` consts work
   inside a `const fn`; `#[from]` and `transparent` work with `sc_error::Error`; `with_class`
   keeps the CLI exit and Python exception identical; `sc-boundary` needs the dependency listed
   (1 line per converting crate's `boundaries/*.toml`).

## 5. Extrapolation

Measured on 10 rows, 12 sites, 4 accessors (`code`, `message`, `backtrace`, `include_chain`).
Use these for the other composer families and crates, then add the deletions that only a full
conversion can show.

| Quantity | Measured | Formula |
|---|---|---|
| Rows | 11 lines / 10 rows, 3 fixed per call; 1.5 per row at 100 columns | `3 + 1.2 x rows` (1.5 x rows if wrapped) |
| Sites | -2.0 per site (range -5 to +2) | `-2.0 x sites`; add `+1 x sites needing with_class`; add `+3 x typed-detail families` |
| Typed detail (one family) | 9 lines: newtype 2, attach helper 3, accessor 4 | `9 x detail types` |
| Accessors replaced | `code`, `message`, `backtrace` are 0 (shared methods); each family-specific accessor becomes a free function | `0` per shared accessor, `4 x family-specific accessors` |
| External consumer | 0 (bridge) to 1 line each; full conversion not measurable here | take from the inventory per consumer; add `+1` per `boundaries/*.toml` and `+1` per `Cargo.toml` |
| Bridge (this slice only) | about 24 lines | `0` in the final shape; drop it |
| Cow ripple | 7 lines + 1 external | `0` if item 4.1 is applied to `sc-error` |
| Excluded-to-counted move | 2 excluded constant lines became 2 counted template lines; `code_table.rs` (2 excluded lines per code) and the `DiagnosticCode` variant (1 counted line per code) disappear in the full conversion | per code: `+1.2` counted row, `-1` counted variant, `-2` excluded; message constants for single-message codes move from excluded to counted |

Worked example for the 96 composer codes (estimate, assumes the same shape as Include):
rows `3 + 1.2 x 96` is about 118 counted lines (about 150 at 1.5 per row); `DiagnosticCode`
variants -96 counted (`schema.rs` prod 130 includes them); `error/core.rs` -81 and the 5 family
files about -150 once all families convert; sites at -2.0 each. The counted total therefore falls
only if the families' hand-written types and accessors are deleted; the rows alone are
roughly line-neutral against the enum variants they replace.

## 6. Reproducing

```text
uvx --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
just lint "" windows
```
