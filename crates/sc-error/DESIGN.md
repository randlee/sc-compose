# sc-error design (phase-aa prototype)

Scratch prototype of ADR-0029 D1, D2 and D7. `sc-error` has no dependencies and
names nothing from sc-compose or ATM. Source: `src/{lib,row,fill,error,macros}.rs`.
Tests: `tests/{error,fill,identity,sample_table,hand_expansion}.rs` plus doctests
(including two `compile_fail` checks of the macro).

## (a) Public API

The block below is compiled verbatim by a throwaway crate (bodies `todo!()`);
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
}

// ---- error.rs
#[derive(Clone)] pub struct Error { /* private, see (d) */ }
pub struct ErrorFields<'a> {                                      // Debug, Clone
    pub code: Option<Code>, pub class: Class, pub severity: Severity,
    pub message: String, pub hint: String,
    pub sources: Vec<&'a (dyn StdError + 'static)>,
}
impl Error {
    pub fn new(code: Code, args: &[&dyn Display]) -> Self { todo!() }
    pub fn from_code(code: Code, detail: impl Display) -> Self { todo!() }
    pub fn uncoded(class: Class, message: impl Display) -> Self { todo!() }
    pub fn with_source(self, source: impl Into<Box<dyn StdError + Send + Sync>>) -> Self { todo!() }
    pub fn with_detail<T: Any + Send + Sync>(self, detail: T) -> Self { todo!() }
    pub fn with_class(self, class: Class) -> Self { todo!() }
    pub fn with_message(self, message: impl Display) -> Self { todo!() }
    pub fn detail<T: Any>(&self) -> Option<&T> { todo!() }
    pub fn code(&self) -> Option<Code> { todo!() }
    pub fn class(&self) -> Class { todo!() }
    pub fn severity(&self) -> Severity { todo!() }
    pub fn message(&self) -> String { todo!() }
    pub fn hint(&self) -> String { todo!() }
    pub fn fields(&self) -> ErrorFields<'_> { todo!() }
}
// impl Display (message only), Debug, std::error::Error (source()), Clone, Send + Sync + 'static

// ---- fill.rs
pub fn fill(template: &str, args: &[&dyn Display]) -> String { todo!() }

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
}
// macro: sc_error::error_codes! { .. }   (#[macro_export])
// #[doc(hidden)] sc_error::__private::ctor_matches(wire: &str, ctor: &str) -> bool   (const fn)
```

## (b) Macro grammar and worked expansion

```text
error_codes! {
    classes { CLASS, CLASS, ... }       // 1+ idents, trailing comma ok
    WIRE as ctor(param, param, ...) => CLASS, Severity, "message", "hint";   // 0+ rows, each ends with ';'
}
```

* `WIRE`: identifier; its text is the wire string. `ctor`: identifier, must be `WIRE`
  lower-cased (checked at compile time, E0080 on mismatch). `param`: identifiers,
  constructor parameter order = placeholder order. `CLASS`: must be declared in the same
  call's `classes` block. `Severity`: `Error | Warning | Info`. `message`, `hint`: string
  literals; `hint` may be `""`.
* Output is one `pub mod codes { .. }` at the call site containing: a `Class` const per class,
  a `Code` const per row, `ALL`, `CLASSES`, `CATALOG`, and one constructor per row.
* Not built (additive later, D7): the optional `description`/`since`/`deprecated` row
  attributes and placeholder types. `CatalogRow` gains the fields when they are.

Worked input (also `tests/hand_expansion.rs`, where the same text is compared with the macro):

```rust
sc_error::error_codes! {
    classes { GRAPH }
    BEADS_GRAPH_CYCLE as beads_graph_cycle(node, edge) => GRAPH, Error,
        "graph has a cycle through {node}", "remove the edge {edge}";
}
```

Full expansion, from `rustc -Zunpretty=expanded` (RUSTC_BOOTSTRAP=1; `cargo expand` is not
installed; paths shortened from `::sc_error::` and the two `env!` calls shown as written):

```rust
/// Declared classes, codes, catalog and constructors.
pub mod codes {
    #[doc = "Class `GRAPH`."]
    pub const GRAPH: ::sc_error::Class = {
        static ROW: ::sc_error::ClassRow = ::sc_error::ClassRow { name: "GRAPH" };
        ::sc_error::Class::new(&ROW)
    };
    #[doc = "Code `BEADS_GRAPH_CYCLE`: graph has a cycle through {node}"]
    pub const BEADS_GRAPH_CYCLE: ::sc_error::Code = {
        static ROW: ::sc_error::CodeRow = ::sc_error::CodeRow {
            wire: "BEADS_GRAPH_CYCLE",
            class: GRAPH,
            severity: ::sc_error::Severity::Error,
            message: "graph has a cycle through {node}",
            hint: "remove the edge {edge}",
            params: &["node", "edge"],
        };
        ::sc_error::Code::new(&ROW)
    };
    const _: () = assert!(
        ::sc_error::__private::ctor_matches("BEADS_GRAPH_CYCLE", "beads_graph_cycle"),
        "constructor name must be the lower-cased code name",
    );
    #[doc = "Builds `BEADS_GRAPH_CYCLE`: graph has a cycle through {node}"]
    #[allow(clippy::needless_pass_by_value, reason = "generated; callers pass temporaries")]
    pub fn beads_graph_cycle(node: impl ::core::fmt::Display,
                             edge: impl ::core::fmt::Display) -> ::sc_error::Error {
        ::sc_error::Error::new(BEADS_GRAPH_CYCLE,
            &[&node as &dyn ::core::fmt::Display, &edge as &dyn ::core::fmt::Display])
    }
    /// Every declared code, in declaration order.
    pub const ALL: &[::sc_error::Code] = &[BEADS_GRAPH_CYCLE];
    /// Every declared class, in declaration order.
    pub const CLASSES: &[::sc_error::Class] = &[GRAPH];
    /// Catalog data for documentation tooling; writes no file.
    pub const CATALOG: ::sc_error::Catalog = ::sc_error::Catalog {
        crate_name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        classes: &["GRAPH"],
        errors: &[::sc_error::CatalogRow {
            code: "BEADS_GRAPH_CYCLE",
            module: module_path!(),            // e.g. "my_crate::codes"
            class: "GRAPH",
            severity: ::sc_error::Severity::Error,
            message: "graph has a cycle through {node}",
            placeholders: &["node", "edge"],
            hint: "remove the edge {edge}",
        }],
    };
}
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

1. **Error layout:** `{ code: Option<Code>, class: Class, args: Vec<String>, message: Option<String>, source: Option<Arc<dyn Error+Send+Sync>>, detail: Option<Arc<dyn Any+Send+Sync>> }`.
   `class` is resolved at build (row class or override) so `class()` is a field read; `message` holds the `with_message`/`uncoded` text; args are stringified once at `new`.
2. **`IntoArgs` is replaced** by `&[&dyn Display]`: no trait to learn, no generics in `new`, and the generated constructors build the slice from `impl Display` params.
3. **Hint returns `String`, not `&'static str` (deviation from D1):** D2's own example hint is `"remove the edge {edge}"`, which has a placeholder and cannot be `&'static`.
4. **`CodeRow.params` added (deviation from D1):** message and hint may use different subsets of the placeholders, so binding by appearance order cannot work; the row must name them, and D7's `placeholders` needs it anyway.
5. **Constructor name is written in the row (`WIRE as ctor(..)`):** `macro_rules!` cannot change identifier case and no proc-macro is allowed; a const assertion makes a mismatch a compile error, so the name is still derived data, just checked not generated.
6. **Statics live inside the const** (`const X: Code = { static ROW..; Code::new(&ROW) }`): no suffix identifiers needed (macro_rules cannot paste), and identity is still one `static` address; needs consts-referencing-statics (Rust 1.83+, workspace floor is 1.98.1).
7. **Classes are idents of the same call:** a row cannot name a class from another crate; a cross-library class is reached with `with_class` on a constructor result. Keeps one `classes` block per library, as D2 says.
8. **Module is emitted, not file-scoped:** the macro writes `pub mod codes { .. }`, so call it from `lib.rs` (giving `crate::codes`); a `codes.rs` file holding only the call would be `crate::codes::codes` unless the call site wraps it differently. The architect may prefer the macro to emit bare items; one-line change.
9. **`Display` prints the message only** (like `thiserror` leaf errors); the cause chain is `source()` / `fields().sources`, so wrapping callers do not duplicate text.
10. **`Debug`** shows code, class, message, source and `has_detail`; never the detail (opaque `Any`, may hold paths or secrets). Uses `finish_non_exhaustive` (clippy `missing_fields_in_debug`).
11. **`Clone`: yes**, with `Arc` for source and detail, so errors can be stored in reports and re-emitted by adapters; `Box` would forbid it.
12. **`PartialEq`/`Eq`: not implemented on `Error`**: source and detail are opaque, so any equality would be partial; tests compare `code()`, `class()`, `message()`. `Class`, `Code` and `Severity` are `Eq` + `Hash`.
13. **`Send + Sync + 'static`** are enforced by a const assertion in `tests/error.rs`.
14. **`std::error::Error::source`** returns the attached source only; `fields().sources` walks the whole chain.
15. **`with_source`/`with_detail` replace**, not append: D1 has one slot each; multiple causes nest through `with_source(inner_error)`.
16. **`from_code` binds one arg** (`{detail}`); other placeholders of that row render `<missing:..>`.
17. **`uncoded` severity** is `Error`; `hint()` is empty; `code()` is `None` (v1.9.0 renderer error).
18. **`Error::severity()` added** (not in D1) because `fields()` and the CLI both need it without building all fields.
19. **`Catalog` is plain `const` data** with literal strings (no reading of statics in const), `crate_name`/`version` from `env!("CARGO_PKG_*")` at the call site, `module` from `module_path!()`. No serde, no file writes (D7); the consumer serializes.
20. **`#[doc(hidden)] __private::ctor_matches`** is the only non-API public item the expansion needs.
21. **Never panics:** `fill`, `new`, `message`, `hint` return text for any input; the only compile-time rejections are the const assertion and ordinary type errors.
22. **Lints:** workspace lints apply (`unsafe_code = forbid`, pedantic); `#![deny(missing_docs)]`; generated constructors carry `#[allow(clippy::needless_pass_by_value)]` with a reason (allowed in generated code per M-LINT-OVERRIDE-EXPECT).

Known limits, stated rather than hidden:

* Identity by address assumes one copy of the crate that declares the rows. Two copies (for example
  a `dylib` boundary, or a row `static` duplicated by a build that merges identical statics) would
  break equality; M-ISOLATE-DLL-STATE already forbids that.
* A template that names an undeclared placeholder compiles and renders `<missing:..>`; the
  per-library table test in D5 (see `every_row_renders_without_a_missing_marker_...`) is what
  catches it.
* If a consuming binary crate never uses a generated `pub` item, rustc's `dead_code` can fire inside
  a private module (seen in a test crate). A library's public `codes` is unaffected.

## (e) Line counts

`uvx --from sc-lint==0.8.9 sc-lint lint line-counts --root . --json`, crate `sc-error`
(production; `tests/` not counted; sc-lint does not count doc comment lines):

| File | prod |
|---|---|
| `src/error.rs` | 143 |
| `src/row.rs` | 122 |
| `src/macros.rs` | 94 |
| `src/fill.rs` | 62 |
| `src/lib.rs` | 11 |
| **total** | **432** |

`just lint "" windows` passes (15 steps, including `line-counts`, `check-xwin`, `clippy-xwin`).
