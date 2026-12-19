# sc-error design (phase-aa prototype)

Scratch prototype of ADR-0029 D1, D2 and D7. `sc-error` has no dependencies and
names nothing from sc-compose or ATM. Source: `src/{lib,row,fill,error,macros}.rs`.
Tests: `tests/{error,fill,identity,sample_table,hand_expansion}.rs` plus doctests
(including two `compile_fail` checks of the macro).

## (a) Public API

The block below is compiled verbatim by a throwaway crate (bodies `todo!()`; re-checked after the revision round);
it matches the real crate's public signatures.

```rust
use core::any::Any;
use core::fmt::Display;
use std::error::Error as StdError;

// ---- row.rs
pub struct ClassRow { pub name: &'static str }
#[derive(Clone, Copy)] pub struct Class(&'static ClassRow);      // Eq/Hash by address; Debug/Display
impl Class {
    pub const fn new(row: &'static ClassRow) -> Self { todo!() }
    pub const fn name(self) -> &'static str { todo!() }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity { Error, Warning, Info }
impl Severity { pub const fn as_str(self) -> &'static str { todo!() } }   // + Display
pub struct CodeRow {
    pub wire: &'static str, pub class: Class, pub severity: Severity,
    pub message: &'static str, pub hint: &'static str,
    pub params: &'static [&'static str],                        // added to D1, see (d)
    pub shares_wire: bool,                                      // declared variant of an earlier wire
}
#[derive(Clone, Copy)] pub struct Code(&'static CodeRow);        // Eq/Hash by address; Debug/Display
impl Code {
    pub const fn new(row: &'static CodeRow) -> Self { todo!() }
    pub const fn wire(self) -> &'static str { todo!() }
    pub const fn class(self) -> Class { todo!() }
    pub const fn severity(self) -> Severity { todo!() }
    pub const fn message(self) -> &'static str { todo!() }
    pub const fn hint(self) -> &'static str { todo!() }
    pub const fn params(self) -> &'static [&'static str] { todo!() }
    pub const fn shares_wire(self) -> bool { todo!() }
}

// ---- error.rs
#[derive(Clone)] pub struct Error { /* private, see (d) */ }
pub struct ErrorFields<'a> {                                      // Debug, Clone
    pub code: Option<Code>, pub class: Class, pub severity: Severity,
    pub message: &'a str, pub hint: String,
    pub sources: Vec<&'a (dyn StdError + 'static)>,
}
impl Error {
    pub fn new(code: Code, args: &[&dyn Display]) -> Self { todo!() }
    pub fn from_code(code: Code, detail: impl Display) -> Self { todo!() }
    pub fn uncoded(class: Class, message: impl Display) -> Self { todo!() }
    pub fn with_source(self, source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self { todo!() }
    pub fn with_detail<T: Any + Send + Sync>(self, detail: T) -> Self { todo!() }
    pub fn with_class(self, class: Class) -> Self { todo!() }
    pub fn with_severity(self, severity: Severity) -> Self { todo!() }
    pub fn with_message(self, message: impl Display) -> Self { todo!() }
    pub fn detail<T: Any>(&self) -> Option<&T> { todo!() }
    pub fn code(&self) -> Option<Code> { todo!() }
    pub fn class(&self) -> Class { todo!() }
    pub fn severity(&self) -> Severity { todo!() }
    pub fn message(&self) -> &str { todo!() }
    pub fn hint(&self) -> String { todo!() }
    pub fn fields(&self) -> ErrorFields<'_> { todo!() }
}
// impl Display (message only), Debug, std::error::Error (source()), Clone, Send + Sync + 'static

// ---- fill.rs
pub fn fill(template: &str, args: &[&dyn Display]) -> String { todo!() }

// ---- check.rs (test helpers for adapters)
pub fn uncovered_classes<T>(table: &[(Class, T)], classes: &[Class]) -> Vec<Class> { todo!() }
pub fn duplicate_wires(lists: &[&[Code]]) -> Vec<&'static str> { todo!() }

// ---- macros.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Catalog {
    pub crate_name: &'static str, pub version: &'static str,
    pub classes: &'static [&'static str], pub errors: &'static [CatalogRow],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogRow {
    pub code: &'static str, pub module: &'static str, pub class: &'static str,
    pub severity: Severity, pub message: &'static str,
    pub placeholders: &'static [&'static str], pub hint: &'static str,
    pub description: &'static str, pub shares_wire: bool,
}
// macro: sc_error::error_codes! { .. }   (#[macro_export])
// #[doc(hidden)] sc_error::__private::ctor_matches(wire: &str, ctor: &str) -> bool   (const fn)
```

## (b) Macro grammar and worked expansion

```text
error_codes! {
    classes { CLASS, CLASS, ... }       // 1+ idents, trailing comma ok
    NAME as ctor(param, ...) [shares WIRE] => CLASS, Severity, "message", "hint"
        [, description = "catalog text"];                  // 0+ rows, each ends with ';'
}
```

* `NAME`: identifier; its text is the wire string unless the row has `shares WIRE`, which makes
  `WIRE` the wire string and marks the row a declared variant (change 7). `ctor`: identifier, must
  be `NAME` lower-cased (checked at compile time, E0080 on mismatch). `param`: identifiers,
  constructor parameter order = placeholder order. `CLASS`: must be declared in the same call's
  `classes` block. `Severity`: `Error | Warning | Info`. `message`, `hint`: string literals; `hint`
  may be `""`.
* `description`: optional, catalog-only text (change 2). Absent means `""`. It is a keyed clause,
  not a positional string, so later optional keys (`since`, `deprecated`) can follow it without
  re-reading old rows.
* Output is bare items at the call site, no wrapper module (change 3): a `Class` const per class,
  a `Code` const per row, `ALL`, `CLASSES`, `CATALOG`, and one constructor per row. A library calls
  the macro from `src/codes.rs` (the file holding only the call) and gets `crate::codes::X`.
* Not built (additive later, D7): `since`, `deprecated` and placeholder types.

Worked input (also `tests/hand_expansion.rs`, where a hand-written copy is compared with the macro;
the copy writes `last(["X"])` as its value `"X"` and `last([false])` as `false`):

```rust
// src/codes.rs
sc_error::error_codes! {
    classes { GRAPH }
    BEADS_GRAPH_CYCLE as beads_graph_cycle(node, edge) => GRAPH, Error,
        "graph has a cycle through {node}", "remove the edge {edge}",
        description = "Raised when the pour graph contains a cycle.";
}
```

Full expansion, from `rustc -Zunpretty=expanded` (RUSTC_BOOTSTRAP=1; `cargo expand` is not
installed). Shown for a call inside `mod codes` of a crate `my-crate` at version 1.0.0 (the test
harness sets those two env vars; the module line is the call site's own `module_path!()`):

```rust
    #[doc = "Class `GRAPH`."]
    pub const GRAPH: ::sc_error::Class =
        {
            static ROW: ::sc_error::ClassRow =
                ::sc_error::ClassRow { name: "GRAPH" };
            ::sc_error::Class::new(&ROW)
        };
    #[doc = "Code `BEADS_GRAPH_CYCLE`: graph has a cycle through {node}"]
    pub const BEADS_GRAPH_CYCLE: ::sc_error::Code =
        {
            static ROW: ::sc_error::CodeRow =
                ::sc_error::CodeRow {
                    wire: ::sc_error::__private::last(["BEADS_GRAPH_CYCLE"]),
                    class: GRAPH,
                    severity: ::sc_error::Severity::Error,
                    message: "graph has a cycle through {node}",
                    hint: "remove the edge {edge}",
                    params: &["node", "edge"],
                    shares_wire: ::sc_error::__private::last([false]),
                };
            ::sc_error::Code::new(&ROW)
        };
    const _: () =
        if !::sc_error::__private::ctor_matches("BEADS_GRAPH_CYCLE",
                    "beads_graph_cycle") {
            {
                ::core::panicking::panic_fmt(format_args!("constructor name must be the lower-cased code name"));
            }
        };
    #[doc = "Builds `BEADS_GRAPH_CYCLE`: graph has a cycle through {node}"]
    #[allow(clippy :: needless_pass_by_value, reason =
    "generated; callers pass temporaries")]
    pub fn beads_graph_cycle(node: impl ::core::fmt::Display,
        edge: impl ::core::fmt::Display) -> ::sc_error::Error {
        ::sc_error::Error::new(BEADS_GRAPH_CYCLE,
            &[&node as &dyn ::core::fmt::Display,
                        &edge as &dyn ::core::fmt::Display])
    }
    /// Every declared code, in declaration order.
    pub const ALL: &[::sc_error::Code] = &[BEADS_GRAPH_CYCLE];
    /// Every declared class, in declaration order.
    pub const CLASSES: &[::sc_error::Class] = &[GRAPH];
    /// Catalog data for documentation tooling; writes no file.
    pub const CATALOG: ::sc_error::Catalog =
        ::sc_error::Catalog {
            crate_name: "my-crate",
            version: "1.0.0",
            classes: &["GRAPH"],
            errors: &[::sc_error::CatalogRow {
                            code: ::sc_error::__private::last(["BEADS_GRAPH_CYCLE"]),
                            module: "w::codes",
                            class: "GRAPH",
                            severity: ::sc_error::Severity::Error,
                            message: "graph has a cycle through {node}",
                            placeholders: &["node", "edge"],
                            hint: "remove the edge {edge}",
                            description: "Raised when the pour graph contains a cycle.",
                            shares_wire: ::sc_error::__private::last([false]),
                        }],
        };
}
fn main() {}
```

## (c) `fill` rules (`sc_error::fill` and row rendering share one scanner)

| Template | Args | Result | Rule |
|---|---|---|---|
| `{a}` | `x` | `x` | placeholder = `{` ASCII ident `}` |
| `{a} {a}` | `x` | `x x` | repeated name reuses its arg |
| `{b} {a}` | `1, 2` | `1 2` | `fill` binds distinct names by first appearance |
| `{a} {b}` | `1` | `1 <missing:b>` | missing arg: visible marker, no panic |
| `{a}` | `1, 2, 3` | `1` | extra args ignored |
| `{{a}}` | `1` | `{a}` | `{{` and `}}` are literal braces |
| `{{{a}}}` | `1` | `{1}` | escape then placeholder then escape |
| `{}` `{ a }` `{a b}` `{0}` `{é}` | any | unchanged | not an ident: literal text, so JSON-ish text survives |
| `{a` / `a}` / `{` / `}` | any | unchanged | unclosed or lone brace: literal |
| `{a}}` | `1` | `1}` | placeholder, then lone `}` literal |
| `{a}` | `{b}` | `{b}` | arg text is never rescanned |
| row message/hint | by `CodeRow::params` | name looked up in `params` | row rendering binds by declared name, not appearance order, so a hint may use a different subset than the message; a name not in `params` renders `<missing:name>` |

All of these are rows of `tests/fill.rs` or `tests/sample_table.rs`.

## (d) Decisions on open points

1. **Error layout:** `{ code: Option<Code>, class: Class, severity: Severity, args: Vec<String>, message: String, source: Option<Arc<dyn Error+Send+Sync>>, details: Vec<Arc<dyn Any+Send+Sync>> }`.
   `class` and `severity` are resolved at build (row value or override) so the getters are field reads; args are stringified once at `new` and kept only for `hint()`.
2. **`IntoArgs` is replaced** by `&[&dyn Display]`: no trait to learn, no generics in `new`, and the generated constructors build the slice from `impl Display` params.
3. **`hint()` returns `String`, not `&'static str` (deviation from D1):** D2's own example hint is `"remove the edge {edge}"`, which has a placeholder and cannot be `&'static`.
4. **`CodeRow.params` added (deviation from D1):** message and hint may use different subsets of the placeholders, so binding by appearance order cannot work; the row must name them, and D7's `placeholders` needs it anyway.
5. **Constructor name is written in the row (`WIRE as ctor(..)`):** `macro_rules!` cannot change identifier case and no proc-macro is allowed; a const assertion makes a mismatch a compile error, so the name is still derived data, just checked not generated.
6. **Statics live inside the const** (`const X: Code = { static ROW..; Code::new(&ROW) }`): no suffix identifiers needed (macro_rules cannot paste), and identity is still one `static` address; needs consts-referencing-statics (Rust 1.83+, workspace floor is 1.98.1).
7. **Classes are idents of the same call:** a row cannot name a class from another crate; a cross-library class is reached with `with_class` on a constructor result. Keeps one `classes` block per library, as D2 says.
8. **Bare items, no `pub mod codes` (revision, change 3):** a library's `src/codes.rs` holds only the call and yields `crate::codes::X`; `CATALOG.module` is the call site's `module_path!()`. Cost: a consumer that never uses a generated `pub` item in a private module sees `dead_code` (tests wrap the call in a `mod`).
9. **`Display` prints the message only** (like `thiserror` leaf errors); the cause chain is `source()` / `fields().sources`, so wrapping callers do not duplicate text.
10. **`Debug`** shows code, class, message, source and the detail count (`details: N`); never a detail (opaque `Any`, may hold paths or secrets). Uses `finish_non_exhaustive` (clippy `missing_fields_in_debug`).
11. **`Clone`: yes**, with `Arc` for source and detail, so errors can be stored in reports and re-emitted by adapters; `Box` would forbid it.
12. **`PartialEq`/`Eq`: not implemented on `Error`**: source and detail are opaque, so any equality would be partial; tests compare `code()`, `class()`, `message()`. `Class`, `Code` and `Severity` are `Eq` + `Hash`.
13. **`Send + Sync + 'static`** are enforced by a const assertion in `tests/error.rs`.
14. **`std::error::Error::source`** returns the attached source only; `fields().sources` walks the whole chain.
15. **`with_source` replaces**, not appends: D1 has one source; multiple causes nest through `with_source(inner_error)`. (`with_detail` is a type-keyed set, see 23.)
16. **`from_code` binds one arg** (`{detail}`); other placeholders of that row render `<missing:..>`.
17. **`uncoded` severity** is `Error`; `hint()` is empty; `code()` is `None` (v1.9.0 renderer error).
18. **`Error::severity()` added** (not in D1) because `fields()` and the CLI both need it without building all fields.
19. **`Catalog` is plain `const` data** with literal strings (no reading of statics in const), `crate_name`/`version` from `env!("CARGO_PKG_*")` at the call site, `module` from `module_path!()`. No serde, no file writes (D7); the consumer serializes.
20. **`#[doc(hidden)] __private::{ctor_matches, last}`** are the only non-API public items the expansion needs (`last` lets an optional clause override a default inside a const initializer).
21. **Never panics:** `fill`, `new`, `message`, `hint` return text for any input; the only compile-time rejections are the const assertion and ordinary type errors.
22. **Lints:** workspace lints apply (`unsafe_code = forbid`, pedantic); `#![deny(missing_docs)]`; generated constructors carry `#[allow(clippy::needless_pass_by_value)]` with a reason (allowed in generated code per M-LINT-OVERRIDE-EXPECT).

Revision round (changes 1-7 from the Include-slice prototype and the inventories):

23. **Details are a type-keyed set (change 4):** `Vec<Arc<dyn Any+Send+Sync>>`, at most one value per type; `with_detail::<T>` first drops any held `T` (`retain`), then pushes; `detail::<T>()` is `find_map(downcast_ref)`. No `TypeId` storage, no map: an empty set is an empty `Vec` (no allocation) and the set holds a handful of entries, so a linear scan is the cheapest correct structure. Composer needs location + include chain + recovery hints on one error; they coexist because their types differ (wrap same-typed payloads in newtypes, as `IncludeChain` already does).
24. **`message()` is `&str`, rendered once at construction (change 1):** `new` fills the template once; `uncoded` and `with_message` store their text; `fields().message` is `&str` too. Callers no longer need `Cow`. `hint()` stays `String` (rendered on demand): it is read only by reporters, and rendering it eagerly would cost an allocation on every error.
25. **`with_severity` (change 5):** the row severity is the default; `with_severity(self, Severity)` overrides it for that error only (composer picks severity per call site for validation and lint codes). Code, class and message are unchanged, and `CATALOG` keeps the row severity (the documented default). `fields().severity` and `severity()` report the override.
26. **Catalog `description` (change 2):** a keyed optional clause on a row, `description = "..."`, copied into `CatalogRow::description` (empty when absent). It is catalog-only: not in `CodeRow`, not rendered into messages, so it costs nothing at run time. A row whose message is `{detail}` documents itself there. Keyed (not a 5th positional string) so `since` and `deprecated` can be added later without touching old rows.
27. **Adapter test helpers (change 6):** `uncovered_classes(table, CLASSES)` returns the classes with no table entry (assert empty); `duplicate_wires(&[A::ALL, B::ALL, ..])` returns repeated wires that were not declared. Plain `fn`s returning `Vec`, so the test prints what is wrong; not const, because the check needs a set and a failing assert should show the data.
28. **Multi-row codes: two rows sharing a wire, not `with_class` + detail (change 7).** A variant is its own row written `VARIANT_NAME as ctor(..) shares WIRE => ..`, so the variant has its own class, severity, message, hint, placeholders and catalog entry, and `Code` equality stays per row (the CLI/Python tables and the catalog can tell the variants apart without reading a detail). `with_class` + detail would keep one catalog row, push the class choice into every call site, and lose the variant's own message and hint in the catalog. `with_class` remains for the composer's four family codes, where the message is identical and only the class moves (ADR-0029 D2).
29. **Sharing is declared and checked (change 7):** `shares WIRE` sets `CodeRow::shares_wire` (and `CatalogRow::shares_wire`). `duplicate_wires` allows a repeat only when the later row has the flag, and reports a flagged row with no earlier row of that wire (an orphan). So an accidental duplicate wire, within or across crates, still fails; the primary row stays unflagged. The const name of a variant is unique (its constructor is that name lower-cased); only the wire string repeats. Catalog consumers get both rows with the same `code` and `shares_wire: true` on the variant; D7's "one base row per code" rule needs the consumer to group on it.

Known limits, stated rather than hidden:

* Identity by address assumes one copy of the crate that declares the rows. Two copies (for example
  a `dylib` boundary, or a row `static` duplicated by a build that merges identical statics) would
  break equality; M-ISOLATE-DLL-STATE already forbids that.
* A template that names an undeclared placeholder compiles and renders `<missing:..>`; the
  per-library table test in D5 (see `every_row_renders_without_a_missing_marker_...`) is what
  catches it.
* If a consuming binary crate never uses a generated `pub` item inside a private module, rustc's
  `dead_code` can fire (seen in a test crate). A library's public `codes` module is unaffected.
* The hand copy in `tests/hand_expansion.rs` is a behavioural twin, not a text diff of the macro output.

## (e) Line counts

`uvx --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json`, crate `sc-error`
(production; `tests/` not counted; sc-lint does not count doc comment lines). First round: 432.

| File | first round | now |
|---|---|---|
| `src/error.rs` | 143 | 149 |
| `src/row.rs` | 122 | 127 |
| `src/macros.rs` | 94 | 101 |
| `src/fill.rs` | 62 | 62 |
| `src/lib.rs` | 11 | 13 |
| `src/check.rs` | - | 22 |
| **total** | **432** | **474** |

Per-change delta (measured by applying the changes in this order and re-running sc-lint; a later
change can shift an earlier one's cost by a line or two):

| # | Change | Delta | Where |
|---|---|---|---|
| 1 | `message()` is `&str`, rendered once | -3 | `error.rs` (the `Option` match goes) |
| 5 | `with_severity`, severity field | +8 | `error.rs` |
| 4 | type-keyed detail set | +1 | `error.rs` |
| 7 | multi-row: `shares` clause, `shares_wire` field, `last` helper | +8 | `macros.rs` +7, `row.rs` +1 |
| 2 | catalog `description` | +2 | `macros.rs` |
| 3 | bare items (no `pub mod codes`) | -2 | `macros.rs` |
| 6 | `check.rs` helpers + `Code::shares_wire()` + 2 re-exports | +28 | `check.rs` +22, `row.rs` +4, `lib.rs` +2 |
| | **net** | **+42** (432 to 474) | |

`just lint "" windows` passes (15 steps, including `line-counts`, `check-xwin`, `clippy-xwin`).
