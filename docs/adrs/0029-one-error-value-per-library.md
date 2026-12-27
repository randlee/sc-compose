# ADR-0029: sc-error, One Shared Error Value Driven by Declared Code Rows

## Status

Accepted (2026-12-18, by Rand Lee: "approve"). Supersedes ADR-0028 D1-D3 where they differ.

**Shortened 2026-12-27.** The rules and design of the two crates moved to their own repository,
[randlee/sc-error](https://github.com/randlee/sc-error) (Rand: "move the adr/nfr/req, design documents"):

- [ADR-0001](https://github.com/randlee/sc-error/blob/develop/docs/adrs/0001-sc-error-design.md): the current rules
- [Decision history](https://github.com/randlee/sc-error/blob/develop/docs/history/adr-0029-decisions.md): the moved text of
  D1, D2, D7 and D9 to D11
- [Design documents](https://github.com/randlee/sc-error/tree/develop/docs/design): 0.2.0, the generator, the trial fixes

This record says how sc-compose uses `sc-error`. Its decisions are the accepted ones, written as they stand after the
amendments of 2026-12-19 to 2026-12-27; the D numbers are kept because other records and the code cite them. The earlier
text, with the prototypes and the state before the conversion, is
[this file at 82fbf01d](https://github.com/randlee/sc-compose/blob/82fbf01d/docs/adrs/0029-one-error-value-per-library.md).

## Rulings by Rand

- **Release.** The change of the error type is a minor release, 1.9.0 to 1.10.0, by a named exception (2026-12-18,
  comp-phase-aa.2). The move to sc-error 0.2 in 1.11.0 has the same kind of exception (2026-12-24). Both are in
  requirements section 6.
- **Scope.** `sc-compose-config` uses `sc-error`; `sc-sha` and its adapters do not (2026-12-19, comp-phase-aa.3).

## Approval provenance

| Decision | Words (Rand) |
|---|---|
| Catalog for sc-docli | 2026-12-18: "generate a file (likely json) from sc-error compile step that can be picked up by docli (sc-docli) and documentation created ... error codes per crate/module and possibly some links back to cli/http" |
| Error text is excluded constant data | 2026-12-14 (ADR-0028): "With move to const error/messages (which are excluded)" |
| Own repository | 2026-12-27: "I created https://github.com/randlee/sc-error to move the 2 sc-error crates so they can be independently published." |

## Context

Before 1.10.0 each library had its own error enums, and the same fact was written several times: the code lists, the class
of each code, and the class-to-exit rule, which was matched by hand in three places. These duplicates caused defects
(comp-upes9, comp-7ddcd, comp-iu9g). One Rust variant per error and one match arm per variant and outcome made the code grow.

## Decision

### D1. The shared crate

`sc-error` holds the infrastructure, written once. It names nothing from sc-compose. Its rules are in sc-error ADR-0001,
sections 1, 2 and 4. sc-compose depends on it with a caret requirement (D12).

### D2. Each library declares its errors once with `error_codes!`

The grammar is in the documentation of the macro, and its rules are in sc-error ADR-0001 section 3. For sc-compose:

- **Who declares.** sc-composer, sc-composer-beads and sc-compose-config each have one `src/codes.rs` that holds only
  the declaration. sc-compose-reports, sc-compose-packs, the CLI and the wheels declare no codes or classes: they use the
  constructors of the libraries and the standard codes of `sc-error`.
- **Prefixes.** `ERR_`, `WARN_` and `INFO_` for composer and config, `BEADS_` for beads. `WARN_BEADS_STAGING_CLEANUP` is a
  composer row, because sc-composer-beads builds its notice from it.
- **Config warnings.** sc-compose-config owns the six `WARN_CONFIG_*` rows for its files and roots. `ConfigWarning` stays an
  enum, and its `code()` returns `sc_error::Code`. Its class `NOTICE` is also declared by sc-composer, with the same
  meaning, so the two are one class.
- **One error type.** The libraries return `sc_error::Error`. `ComposeError`, `BeadComposeError`, `ReportsError` and
  `PackError` are aliases of it. What a library adds is a free function: `diagnostics`, `hints`, `recovery_hints`,
  `include_chain`, `error_location`, `error_column` and `render_site` in sc-composer; `error_stage` and `error_code` in
  sc-composer-beads. One type stays beside it: `check_rendered_output` and `check_rendered_output_with_meta` return
  `OutputCheckError`, which holds a reason and the diagnostics.
- **Typed details.** Structured values are details with their own type, such as `IncludeChain`, `RecoveryHints` or
  `RenderLocation`. Their document keys in sc-composer are `location`, `include_chain`, `attempted_paths`,
  `extraction`, `diagnostics`, `hint_kinds` and `output_check`. Other values, such as a row's parameters, `path`,
  `allowed_roots` or `skipped_roots`, are plain fields.
- **Positions.** A position that is not known is null. `location` gives the line of the original source, not of the
  expanded text. One exception: for `ERR_RENDER_JSON_MALFORMED` and `ERR_RENDER_JSON_DEPTH_LIMIT` the line and column are
  those of the rendered output, although `location` names the template (comp-src7t).
- **One code, several messages.** The row's message is `{detail}`, and the caller passes text filled from a message
  constant. Such a row has a `description`.
- **One code, several rows.** `BEADS_GRAPH_PLAN_PATH_INVALID` and `BEADS_GRAPH_PLAN_CHANGED` share the code text of another
  row. Code that must tell them apart uses `Code::same_row`.
- **A code chosen at run time** uses `Error::from_code`, and so does a shared helper that receives the row as an argument.
  Other sites use the row's constructor.
- **Line counts.** `codes.rs` files are data. They are listed in `sc-lint.toml` `[line_counts.exclusions]`.

**Severity per site.** An `Error` has the severity of its row. sc-composer's `Diagnostic` has its own severity, because the
validation policy and the template lint choose it for each case.

**Class overrides.** See D9 item 6.

### D3. One outcome table

- The CLI has one table from class to exit status, `CLASS_EXIT` in `crates/sc-compose/src/exit_codes.rs`. A class that is
  missing from it exits with `VALIDATION_OR_RENDER_FAIL`; a test checks that every linked class is in it.
- One exception stands beside the table: `BEADS_GRAPH_ID_INVALID` exits with 3 when the request cannot be parsed
  (`commands/bead.rs`). Its class is `EXECUTION`.
- Known gap (comp-src7t): three sites that cannot serialize a result exit with 3 for `ERR_INTERNAL`, where the table and
  the overlay of D7 say 2. The table is right; the sites are to be corrected.
- The wheels have no table. They return the error (D9 item 4).

### D4. One helper per rule

`sc_error::fill` is the only function that fills a message constant. `public_path_display` in sc-composer is the only rule
for removing the Windows verbatim prefix from a path that is shown, and sc-composer-beads uses it. `to_forward_slash` makes
forward-slash text, which is not a display path.

### D5. Contract

Code texts, exit statuses and the fields of the error document are contract. The wording of a message is not.
`crates/sc-compose/tests/error_contract.rs` compares real CLI failures with a fixture. The fixture started from v1.9.0 and
records the document of 1.10.0; paths and operating-system values are normalized in it.

### D6. Logging

The CLI logs through its own observer (`observer_impl.rs`), with the code text of the error. If sc-observability offers
`Logger::log_error(&sc_error::Error)`, the CLI calls that and its own function is removed.

### D7. Error catalog for documentation

The format and its schema belong to `sc-error` (ADR-0001 section 6). sc-compose writes these files in `docs/errors/`, and
docli reads them:

- One `<crate>.errors.json` per crate that declares codes, and `sc-error.errors.json` for the linked version of `sc-error`.
- One overlay for the CLI, `sc-compose.cli.overlay.json`, with the exit status of each code, from `CLASS_EXIT`. A code
  whose class can be overridden (D9 item 6), and the exception of D3, have no value there; they are in its `omitted` list.
- A test compares each file with the code and fails on any difference. It writes the files only when
  `SC_ERROR_CATALOG_UPDATE` is set.
- A code text is unique over all crates; a CLI test checks it.
- `schemas/catalog-1.json` and `schemas/error-1.json` are copies of the schemas in the `sc-error` package.

### D8. Crossing bindings

Each binding hands out the error document (D9 item 3). The library that owns a typed detail converts it to document
fields, by implementing `sc_error::Detail`.

### D9. Standard codes, one error document, no uncoded errors (Rand, 2026-12-21)

This applies ADR-HEX-0003 (randlee/hexide#21). Items 1, 2, 3 and 4b are rules of `sc-error` and moved to its ADR-0001
section 5. A library of this repository does not add a code only to get other wording than a standard code has.

2a. Errors are read by agents, so every code has a hint that says what to change. A test in each declaring crate fails when a
    row has no hint. A caller may add hints for its case. Values that a program needs, such as an argument name, the
    expected and given values or a path, are in the details.
3. The CLI's `--json` error, the Python value and the beads receipts send `Error::to_json` unchanged. No adapter rewords or
   reclassifies an error.
4. The Python bindings return `T | ScError` and raise nothing for a library failure. A missing, surplus or unknown
   argument stays a Python `TypeError`. Known gap (comp-src7t): the `relations` getter of the beads wheel, and the getters
   and functions of the `sc_compose` wheel that return JSON values, raise `ValueError` when they cannot serialize.
4a. No surface that carries the document leaves out information. A test sends one failure that fills every field through
    each of them and compares the whole document. The CLI's text for people is a selection.
4c. `BeadDiagnostic` carries the full document; its keys `code`, `message`, `details` and `recovery` are taken from it. Each
    wheel has its own `ScError` class with the same fields, because CLAUDE.md rule 13 forbids a shared crate.
4d. The sc-sha bindings are outside D9: sc-sha does not depend on `sc-error` (CLAUDE.md rule 8).
5. The CLI and both `sc-error` wheels catch a panic at their boundary and return it as `ERR_INTERNAL`. Known gap
   (comp-src7t): the CLI's argument parsing and the getters of the wheels run outside that guard.
6. A class override (`with_class`) is used only where no code fits. These are all of them, in `crates/sc-composer/src`; a CLI
   test pins their number:

| Site | Class | Why |
|---|---|---|
| `include/expansion.rs`, `include/fingerprint.rs` | `INCLUDE` | `ERR_CONFIG_READ` for a user's include target (ADR-0026 D12) |
| `resolver.rs` | `RESOLVE` | a file-system failure while a template path is resolved |
| `render_check.rs` | `VALIDATION` | rendered output that is not valid JSON |
| `renderer.rs` | `RENDER` | `ERR_VAL_UNBOUND_VARIABLE` found while rendering |
| `var_file/mod.rs` | `CONFIG` | a variable file whose content is not valid |

7. The code texts and Python types that changed under D9 shipped in 1.10.0 and are in its changelog.

### D10. sc-error 0.2

Moved to sc-error ADR-0001, which has the current rules. sc-compose uses 0.2 from 1.11.0. What that changed here is in
[phase ad](../plans/phase-ad/design.md). The minimum Rust version of this workspace is in ADR-0027 D7.

### D11. The generator

Moved to sc-error ADR-0001 sections 2 and 3. sc-compose does not depend on `sc-error-macros` directly.

### D12. sc-error has its own repository (2026-12-27)

1. `sc-error` and `sc-error-macros` are developed in and published from randlee/sc-error, starting with 0.2.1. A change to
   them is proposed, decided and recorded there.
2. sc-compose uses the published crate with a caret requirement. Its release list does not hold the two crates (issue #1360).

## Consequences

- Adding an error is one row and its call site; there is no enum, match or stub to edit. The change also adds the code to
  the [registry](../error-code-registry.md), writes the catalog files again (D7), and corrects a test that pins the number
  of codes.
- An application that uses `sc-error` receives the errors of sc-composer as its own error type, without conversion.
- Any crate of this repository except `sc-sha` and its adapters may depend on `sc-error`, which depends on nothing here
  (CLAUDE.md rules 8 to 10 and 17).
