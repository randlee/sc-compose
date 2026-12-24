# Phase ad: sc-error 0.2 design

Status: **P1 to P5 accepted by the reporting team**, with one fix required; the fix and its smaller points are in this
revision ([review](https://github.com/randlee/sc-compose/pull/1316#issuecomment-8049043403), answers in section 1.1). No product code exists yet.
**The release is 0.2.0, not 1.0** (owner decision D1, 2026-12-24). The reporting team reviewed this text when it said 1.0; section 8
says what that changes for it.
Covers issues [#1303](https://github.com/randlee/sc-compose/issues/1303) to
[#1310](https://github.com/randlee/sc-compose/issues/1310), all eight, none deferred.
Base: develop `c34ef15d`, `sc-error` 0.1.0.

## 1. For the reviewer

`sc-error` 0.2 keeps one `Error` type for every library. It changes five things: errors with up to two
simple values allocate nothing, messages are built when read, codes may contain dots, codes are compared by
their text, and any crate can declare a named group of codes to match exhaustively.

| Issue | Asked | This design | Same as asked? |
|---|---|---|---|
| #1303 | Message built on read; no allocation without arguments | Done as asked; `message()` returns `Cow<'_, str>` | Yes, see P3 |
| #1304 | Two inline scalar arguments | Done as asked; opt-in per parameter (`status: i64`) | Yes |
| #1305 | Explicit wire text, `.` allowed | `wire "DEVICE.LOST"` clause, checked at compile time | Yes |
| #1306 | An enum per `error_codes!` declaration | A group that `covers codes::ALL`; same guarantee, one macro | **Different form, P1** |
| #1307 | Scoped subsets in any crate | `error_group!`; `Scoped<T>` wrapper left out | **Mostly, P2** |
| #1308 | Identity by wire text | Done as asked | Yes, with a limit, P4 |
| #1309 | Strategies guide | Nine sections, each compiled as a doctest | Yes |
| #1310 | Agreed 1.0 surface | This release is the agreed surface, as 0.2.0. 1.0 comes later | **Partly:** the 1.0 promise and date stay open |

**The five points the reporting team was asked about, all accepted.** Everything else follows the issues.

- **P1. Groups replace the separate `Kind` enum of #1306.** `error_group! { pub enum DeviceError covers
  codes::ALL { ... } }` gives the whole-crate enum. Adding a code without adding a variant fails to compile.
  One feature instead of two that do the same job.
- **P2. No `Scoped<T>` wrapper in 0.2.** #1307 calls it optional. It would let a
  signature name its errors, and its caller could match without a `None` arm. But an `Error` says which code it holds only
  at run time, so the compiler cannot check the claim: every shared `Error` entering a scoped function needs a
  conversion that can fail. The other direction is free (`?` turns a `Scoped<T>` into an `Error`). A minimal version
  works in the prototype at 64 bytes, using only what 0.2.0 provides, so it can be added in 0.2.x without breaking anyone.
- **P3. `message()` returns `Cow<'_, str>`, not `Cow<'static, str>`.** A message set with `with_message` can then
  be borrowed instead of copied. To write a message with no allocation at all, format the error (`write!(out, "{error}")`).
- **P4. Text identity cannot join two incompatible versions of `sc-error`.** 0.1 and 0.2, or 0.2 and a later 0.3,
  are different Rust types, so passing one's `Error` to the other does not compile. Section 6 says what does
  work, including `OpenError::of_wire(text)`.
- **P5. Rust 1.94.1 becomes the minimum version** of `sc-error` and our other libraries, down from 1.98.1 (section 8).

### 1.1 Answers to the review

| Point raised | Answer |
|---|---|
| Integer types too narrow (required fix) | Done: `i32`, `u32` and `usize` are accepted and widened by the constructor (4.3) |
| No `f64` | Added. It fits: 64 bytes, no allocation with two floats (4.3) |
| Classes merge silently | New check `conflicting_classes` (6) |
| Wire text: rule and pattern disagree | The rule stands and the pattern changes: every segment starts with a letter (5.1) |
| Two `&'static str` not measured | Measured: 0 allocations. One text and one `usize`: 0 |
| Nothing run on Linux or Windows | Still open. CI runs the size and allocation tests on both before the trial build |
| ULID stamp allocates | A `ulid` parameter was tried and allocates nothing, so it is included (4.3) |

## 2. Goal and evidence

Goal: a library can use one error type everywhere, including code that may not allocate, and an application can
handle errors from many libraries without translating them.

The core of this design was built as a throwaway prototype, so the numbers and signatures below come from
compiled code. The prototype is not the implementation and will not be merged.

| Check | Result |
|---|---|
| `size_of::<Error>()` and `size_of::<Result<(), Error>>()`, 64-bit | 64 bytes each |
| Allocations: create, clone, read code/class/severity, match a group, read message, drop; no parameters | 0 (today: 4 allocator calls to create and drop) |
| Allocations: create, clone, drop with two integers | 0 |
| Allocations: one or two `&'static str`; `i32` and `usize`; two `f64`; `&'static str` and `usize` | 0 |
| Allocations: writing a two-integer message to a `fmt::Write` | 0 |
| Allocations: three scalars / one text and one integer / no parameters plus one hint | 2 / 3 / 3 |
| Wrong uses rejected by the compiler (section 5.3) | 7 of 7 tried |
| All workspace code compiled on Rust 1.94.1, ignoring declared versions; `sc-error` also on 1.87 | Both pass |
| The seven crates that do not use `sc-config`, on 1.94.1 with declared versions enforced | Pass; the other five are refused (10.2 item 5) |
| sc-compose tests against the prototype | 2,258 pass, 6 fail |
| sc-compose lines changed outside `sc-error` to compile | 27, in 16 files |

The allocation counts are the same in debug and release builds. Five of the six failures are `sc-error`'s own
tests that state the old comparison rule; the sixth is explained in section 10.2.

**Not built in the prototype:** the hidden row constructors and `#[non_exhaustive]` types (5.5), the schema
changes (7), the guide (9), and any run on Linux or Windows.

## 3. What changes, in one example

```rust
// A library's codes.rs
sc_error::error_codes! {
    classes { DEVICE = "The device failed." }
    DEVICE_LOST as device_lost() wire "DEVICE.LOST"
        => DEVICE, Error, "device lost", "Reconnect the device.";
    TIMEOUT as timeout(status: i64, index: u64 = "Slot that timed out.")
        => DEVICE, Error, "status {status} at slot {index}", "Retry the call.";
}

// Any crate, over codes from any crates
sc_error::error_group! {
    /// What opening a device can report.
    pub enum OpenError {
        DeviceLost = codes::DEVICE_LOST,
        Timeout    = codes::TIMEOUT,
        Busy       = other_crate::codes::BUSY,
    }
}

// The function still returns the shared error
match OpenError::of(&error) {
    Some(OpenError::DeviceLost) => reconnect(),
    Some(OpenError::Timeout | OpenError::Busy) => retry(),
    None => return Err(error),      // not one of these: pass it on unchanged
}
```

`timeout(-7, 3)` allocates nothing, and its document is:

```json
{"schema":"sc-error/1","code":"TIMEOUT","class":"DEVICE","severity":"error",
 "message":"status -7 at slot 3","details":{"status":-7,"index":3},"hints":["Retry the call."],"cause":[]}
```

## 4. The error value (#1303, #1304)

### 4.1 Layout

```rust
pub struct Error {                     // 64 bytes on 64-bit targets
    code: Code,
    inline: [Scalar; 2],               // i64, u64, f64, bool, &'static str, Ulid, or empty
    context: Option<Box<Context>>,     // None unless something below is present
}
struct Context {                       // private
    args: Vec<Arg>,                    // used when an argument is text or there are more than two
    class: Option<Class>,              // with_class
    message: Option<String>,           // with_message
    source: Option<Arc<dyn StdError + Send + Sync>>,
    details: Vec<Entry>,
    hints: Vec<String>,
}
```

- The layout is private. The size is documented, and a test holds it at 64 bytes or less on 64-bit targets.
- If any argument is owned text, or there are more than two, all arguments go to `Context`. There is one
  place to look, never a split.
- `Error` stays `Clone + Send + Sync + 'static` and takes no type parameter.

### 4.2 Signatures

```rust
impl Error {
    pub fn new(code: Code, args: impl AsRef<[Arg]> + Into<Vec<Arg>>) -> Self;   // was &[&dyn Display]
    pub fn from_code(code: Code, detail: impl Display) -> Self;                 // unchanged
    pub fn message(&self) -> Cow<'_, str>;                                      // was &str
    pub fn code(&self) -> Code;             // never allocates
    pub fn class(&self) -> Class;           // never allocates
    pub fn severity(&self) -> Severity;     // never allocates
    // internal, argument, usage, io, from_panic, with_*, detail, fields, to_json: signatures unchanged
}
pub struct Arg(/* private */);              // new
impl Arg { pub fn display(value: impl Display) -> Self; }
// impl From<T> for Arg, for T = i32, i64, u32, u64, usize, f64, bool, &'static str, Ulid
pub struct Ulid(/* private */);             // new; From<u128>, Display as 26 characters
// ErrorFields::message: Cow<'a, str>  (was &'a str)
```

- `Error::new` accepts an array or a `Vec`, so table tests that build every row keep working.
- `message()` borrows for a row without placeholders and for a replaced message, and allocates otherwise.
  `Display` writes straight to the formatter and does not allocate.
- Argument values are captured when the error is created, so a later read never shows a changed value. Only
  the formatting moves. A message that is read often is formatted each time; keep the string if that matters.
- The rule that a message must not repeat its source text stays a debug-only check.

### 4.3 Typed parameters

A parameter may name one of nine types without quotes: `i32`, `i64`, `u32`, `u64`, `usize`, `f64`, `bool`, `str`
(meaning `&'static str`) and `ulid` (`sc_error::Ulid`).
The constructor then takes exactly that type.

| In the row | Constructor takes | Stored | In `details` |
|---|---|---|---|
| `status: i32` or `i64` | That type | Inline, as `i64` | `"status": -7` |
| `index: usize`, `u32` or `u64` | That type | Inline, as `u64` | `"index": 3` |
| `rate: f64` | `f64` | Inline | `"rate": 59.94` |
| `phase: str` | `&'static str` | Inline | `"phase": "open"` |
| `path` or `path: "text"` | `impl Display` | Owned text | Not present, as today |

- Quoted labels stay documentation only, so **no existing row and no existing JSON document changes**.
- A typed value also appears under its name in `details`, as a number, bool or string. A detail set by the
  caller with the same key wins, then the typed value, then the row's static detail.
- The constructor widens the integer, so a C status or an index needs no cast. Widening never changes the value.
- **Floats.** `RATE as rate(hz: f64, slot: usize) => ..., "rate {hz} Hz at slot {slot}"` called as `rate(59.94, 3)` reads
  `rate 59.94 Hz at slot 3`. The message uses Rust's normal float text (`2.0` reads `2`); the JSON number is the shortest
  one that reads back to the same value (`2.0`). JSON has no NaN or infinity, so those appear in `details` as the text
  `"NaN"`, `"inf"` or `"-inf"`, and a reader of a float detail must allow for that. `f32` is not accepted, because
  widening shows digits the caller never wrote (`0.1` becomes `0.10000000149011612`); such a caller writes `f64::from(x)`.
- **ULIDs.** `LOST as lost(status: i32, id: ulid) => ..., "status {status} (id {id})"`. The caller makes the ULID and passes its
  128 bits as `Ulid::from(value)`; `sc-error` has no clock or random source and never creates one. It is shown as the usual 26
  characters in the message and in `details`. Only a row that declares it can carry one: stamping every error would need
  16 more bytes in each `Error` and break the 64-byte limit.
- An unsupported type (`n: i16`) does not compile. More types can be added in 0.2.x.

## 5. Codes, wire text and groups (#1305, #1306, #1307)

### 5.1 Row grammar

```text
NAME as ctor(param [: type | : "label"] [= "text"], ...) [wire "TEXT" | shares NAME] => CLASS, Severity, "message", "hint"
    [, description = "text"] [, details { key: "value" }];
```

- Without `wire`, the wire text is the constant's name, as today. `ctor` is still the lower-cased `NAME`.
- Allowed text: `^[A-Z][A-Z0-9_]*(\.[A-Z][A-Z0-9_]*)*$`, checked at compile time. Every segment starts with a letter, so
  `A.1`, `A._`, `A..B`, `1A` and lower case are rejected. Starting strict is safe: a later release can allow more without breaking anyone, but not less.
- `shares NAME` takes the wire text of that code, including a dotted one. `shares` and `wire` cannot be combined.
- **Reasons to keep `.` out:** we searched this repository and found none in the CLI, logging, catalogs or JSON
  document. One rule goes in the docs: an adapter that turns codes into identifiers (our Python wheels expose
  each code as an attribute) cannot use a dotted code as the attribute name. No sc-compose code has a dot.

### 5.2 `error_group!`

```rust
error_group! {
    #[non_exhaustive]                                  // optional: any attributes
    pub enum DeviceError covers codes::ALL {           // any visibility; `covers` is optional
        /// Shown in the generated docs.
        Lost = codes::DEVICE_LOST,
        Timeout = codes::TIMEOUT,
    }
}
// generates: Clone, Copy, Debug, PartialEq, Eq, Hash, and
impl DeviceError {
    pub const ALL: &'static [Self];
    pub const fn code(self) -> Code;
    pub fn of(error: &Error) -> Option<Self>;
    pub fn of_code(code: Code) -> Option<Self>;
    pub fn of_wire(wire: &str) -> Option<Self>;        // for text from JSON, C or another version
}
```

- A group needs only the public `Code` constants of the crates it lists. One code may be in many groups.
- `covers LIST` makes the build fail when a code in `LIST` has no variant. This is what #1306 asks for.
- Looking up a group never allocates. It compares text with each member in turn.
- A code declared with `shares` matches the variant of the code it shares, and is covered by it.

### 5.3 What the compiler rejects (each tried)

A `match` missing a variant; a covering group missing a code; a code listed twice; wire text `A..X`; wire
text `a.x`; text passed to an `i64` parameter; an unsupported parameter type.

### 5.4 Groups across crates, and which to choose

A `pub` group is part of its crate's API. Other crates can match it, name it in signatures and re-export it.
They cannot add members, but they can declare their own group from the same codes.

| Declare | Use when | When a member is added |
|---|---|---|
| `pub(crate) enum` | Handling errors inside one crate (the default) | Only that crate's matches must change |
| `pub enum` | The set is a deliberate promise to callers | Callers stop compiling: a breaking release |
| `#[non_exhaustive] pub enum` | Callers should match, but the set will grow | Callers keep compiling; the new member hits their `_` arm |
| The consumer's own group | The consumer decides which errors matter | Nothing changes for the consumer |

Adding a code to a library breaks nobody. Only adding a member to a public exhaustive group does. A public
group with `covers codes::ALL` therefore makes every new code a breaking change; use it only for a set meant
to be fixed, or add `#[non_exhaustive]`.

### 5.5 Keeping room to grow

- `CodeRow`, `ClassRow`, `Code::new` and `Class::new` leave the public API. The macro reaches them through hidden
  functions. Otherwise adding one field to a row would be a breaking change.
- `ErrorFields`, `Cause`, `Catalog`, `CatalogEntry` and `PlaceholderDoc` become `#[non_exhaustive]`.
- `Severity` and `Field` stay exhaustive: the JSON schema closes both sets.

### 5.6 No procedural macros, no generator

`sc-error` stays one crate with `macro_rules!` macros and no dependencies. There will be no `sc-error-macros`
crate. Its only gain would be deriving `DeviceLost` from `DEVICE_LOST`. Its cost would be a second crate and `syn`
and `quote` in every consumer's build. Writing the variant name also lets it differ from the code's name. If a
later need cannot be met this way, a macro crate can be added later without breaking anyone.

### 5.7 Stable numbers for codes: not in this release

The wire text is the stable identity. Rust's own enum numbers follow declaration order and must not be stored.
If a C interface or stored record needs numbers, a later release can let a group assign them explicitly, with a check
that released numbers are never changed or reused. Nothing in the eight issues asks for it.

## 6. Identity by text (#1308)

- `Code` equals `Code` when `wire()` is equal; `Class` equals `Class` when `name()` is equal. Hashes follow the text.
  The address is compared first, as a shortcut.
- `Code::same_row(self, other) -> bool` is new. It tells a `shares` variant from its base inside the crate that
  declares both. Everywhere else they are the same code.
- `duplicate_wires` keeps its behaviour. A code text must be unique in one application, except for `shares`.
- **Two classes with the same name in different libraries become the same class.** An application that gives
  them different exit codes must decide by code instead. The guide says so.
- **`conflicting_classes(&[Catalog]) -> Vec<&'static str>` is new** and catches that case. An application's test passes it the
  `CATALOG` of every library it links and asserts the result is empty. A repeated class name is reported unless both
  libraries give it the same, non-empty description.

| Situation | Recognised? |
|---|---|
| Two versions of one library in a build, both using `sc-error` 0.2.x | Yes. This is the case that silently fails today |
| Several crates asking for different 0.2.x versions of `sc-error` | Yes. Cargo builds one copy |
| `sc-error` 0.1 or 0.3 beside 0.2 in one build | Not as values: different types, a compile error. Use `of_wire(error.code().wire())` |
| Separately built shared libraries, a C interface, another process | Never pass Rust values. Send `to_json()` or the code text and use `of_wire` |

## 7. JSON document, schema and catalog

| Item | Change | Schema version |
|---|---|---|
| Error document | None for existing rows | `sc-error/1` |
| Document `code` pattern | Allows dots between segments | `sc-error/1`; a reader that copied the old pattern must update before it sees a dotted code |
| Catalog `code` | Unrestricted text today; gets the same pattern | `sc-error/catalog/1` |
| Catalog placeholder `type` | Holds the type word from the row (`i32`, `f64`, `str`, ...) for a typed parameter | `sc-error/catalog/1` |

A 0.2.x release may add optional keys to either schema. Removing, renaming or retyping a key needs a new schema version.
Readers must ignore keys they do not know. Groups are not in the catalog; nothing reads them there.

## 8. What 0.2 promises (#1310)

**Compatibility statement (to go in the README):**

> `sc-error` is not yet 1.0. Within 0.2.x, code that compiles against 0.2.0 keeps compiling, apart from the minimum
> Rust version: a 0.2.x release may add functions, macro clauses, parameter types and optional JSON keys, and it does
> not change the text of a standard code, the meaning of a JSON key, or the rule that codes are equal when their text
> is equal. `Error` stays at 64 bytes or less on 64-bit targets, and creating, cloning and dropping an error with up to
> two typed values and nothing attached never allocates. A later 0.3 may break any of this; the changelog names each change.

- **What it means for a consumer.** Cargo treats 0.2 and 0.3 as incompatible, and their `Error` types differ. When 0.3
  comes, every crate that exchanges `Error` values has to move together. So all known requests are in 0.2.0, and a 0.3
  is made only for a defect or a need that 0.2.x cannot meet by adding.
- **1.0** follows once the consumers named in #1310 have used 0.2 and need no breaking change. It has no date.
- **Features only add.** No feature changes the size, layout or behaviour of `Error`. The only feature is
  `conformance`, which adds test helpers. `serde` stays out of the crate.
- **Minimum Rust version: 1.94.1** for `sc-error` and the other libraries. atm-core and sc-observability build with
  1.94.1 today, and 0.1.0 declares 1.98.1, so Cargo refuses it there. A change is named in the changelog, and the value is
  never newer than the oldest version used by the consumers named in #1310.
- **Versions.** Libraries depend on `sc-error = "0.2"` and never pin an exact version. A library that returns `Error`
  re-exports it, so its users need no direct dependency.
- **Date.** 0.2.0 ships with sc-compose 1.11.0, after the reporting team accepts it. There is no date before that.

## 9. Strategies guide (#1309)

File: `crates/sc-error/docs/strategies.md`, linked from the README and included in the crate's rustdoc so every
example is compiled. Each section gives the recommended strategy, the alternative and the trade-off.

| Section | Recommended | Alternative, and its cost |
|---|---|---|
| 1. Library author | Add a code when a caller would act differently. Message: what happened. Hint: what to change. Details: values a program reads. Source: the underlying error | One code with varied text: less to declare, but callers cannot tell cases apart |
| 2. Between crates | Return the error unchanged with `?`; add a hint or detail. Use a new code with `with_source` only when the caller's action differs. No `From<io::Error>`: it would lose the path | Wrap at every layer: more context, but the original code is buried |
| 3. Matching | Own group, exhaustive inside a crate; `None` arm at boundaries (5.4) | Public exhaustive group: callers are complete, and each new member breaks them |
| 4. Applications | One table from class to exit code or HTTP status, tested with `uncovered_classes` and `conflicting_classes`; send `to_json()` unchanged; turn panics into `Error::internal` at the boundary | Table by code: finer, and must grow with every code |
| 5. Real-time code | Rows with zero to two typed parameters and nothing attached; test with a counting allocator | Attach text and details off the hot path: richer, allocates |
| 6. Versions | `sc-error = "0.2"`; re-export from libraries (section 6) | Exact pins: they force duplicate copies or an unsolvable build |
| 7. Sensitive data | Nothing is redacted. Keep secrets out of messages, arguments, details, hints and sources, because `to_json()` sends all of them | Redact in the adapter: easy to miss a field |
| 8. Bindings | Python returns `T | ScError` and raises nothing for library failures (ADR-0029 D9). C passes the code text and JSON document | Exceptions: familiar in Python, but lose the shared shape |
| 9. Migration | Declare rows with `wire "OLD.CODE"`; return `Error`; replace each old enum with a group so existing `match` code keeps its shape; delete the enum | Convert at the boundary with both types: slower, two sources of truth |

## 10. Impact on sc-compose, and how it adapts

### 10.1 What users see

| User | Effect |
|---|---|
| CLI, JSON and exit codes | None. Same codes, documents and exit statuses |
| Python wheels | None. `message` is still a `str` |
| Templates | None |
| Rust callers of our libraries | Must move to `sc-error` 0.2. `error.message().to_owned()` becomes `.into_owned()`. Matching on `code()` still works |

### 10.2 What changes in our code

1. **Callers of `message()`.** 27 lines in 16 files, almost all `.to_owned()` to `.into_owned()`. They change in the
   same commit as the error value, because the workspace does not compile in between.
2. **Two places rely on telling a `shares` variant from its base**, and would change behaviour silently:
   - `crates/sc-composer-beads/src/graph.rs:107`, `POLICY_ERRORS`: for a request with a revision policy, an ordinary
     `BEADS_GRAPH_CONFLICT` would be returned as an error instead of recorded in a receipt.
   - `crates/sc-composer-beads/src/error_json.rs:50`, `refused`: `BEADS_OUTPUT_PATH_INVALID` would gain a
     refusal diagnostic in the receipt.

   Both use `same_row` instead, which keeps today's behaviour. We found these by reading the code; **no
   existing test failed for either**, so the work adds a test for each before the comparison rule changes. A third
   site, `graph.rs:726`, also matches a shared code, but its result is the same either way.
3. **Tests that state the old rule** (`identity.rs` and `sample_table.rs` in `sc-error`; `error_catalog.rs` in
   sc-composer-beads) are rewritten to state the new one. One CLI test (`command_error.rs:303`) builds a class row by
   hand and moves to a declared class. This is a rule change, not a weaker test.
4. **Class tables.** sc-composer and sc-compose-config both declare `NOTICE`. They become one class, and both already
   mean exit 0, so one row of `CLASS_EXIT` is removed. No other class name repeats. Their descriptions are already the same text, so
   `conflicting_classes` passes; a test asserts it over all our catalogs.
5. **Minimum Rust version.** The workspace declares 1.94.1. Five crates keep 1.98.1 because they use `sc-config`, whose
   releases since 0.3.0 all declare 1.98.1: `sc-compose-config`, `sc-compose-packs`, `sc-compose` and the two Python
   wheels that read configuration. Their code compiles on 1.94.1 today, so they can follow when `sc-config` lowers its
   number. No library that atm-core uses is among them. An existing CI job gains two checks on 1.94.1: all code, ignoring
   declared versions, and the seven other crates with them enforced.
6. **Release toolchain.** The CLI, the wheels and the other binaries are built with the latest stable Rust, 1.101.0 today;
   1.98.1 is pinned now. The pin stays an exact number, so builds are repeatable, and is raised as part of preparing each release.

### 10.3 What sc-compose does not do

- It does not convert existing rows to typed parameters. That would add keys to `details` in shipped JSON for no
  asked benefit. New rows may use them.
- It does not rename codes or add dots.
- It does not add groups to its own code. Its few `code() ==` checks each handle one case. The examples and
  tests in `sc-error` exercise groups.

### 10.4 Records to amend

ADR-0029 D1 (signatures, identity, minimum Rust version), D2 (grammar) and D7 (code pattern), as one dated
amendment; ADR-0027 D7 (Rust floor, now only for crates that use `sc-config`); requirements section 6 (release rule, D2 below); architecture 3.10; `boundaries/sc-error/shared-library.toml`;
`docs/error-document.md`; both schemas; `sc-error`'s README and changelog.

## 11. Delivery

Each wave gets the normal reviews. Line figures are production lines, estimated from the prototype, which grew
`sc-error/src` by about 300 lines including documentation.

| Wave | Work | Issues | Owns | Needs |
|---|---|---|---|---|
| 1 | a. Tests for the two `shares` behaviours in 10.2 | #1308 | `sc-composer-beads` tests | none |
| 1 | b. Error value, `Arg`, typed parameters, message on read; the 27 caller lines | #1303, #1304 | `sc-error` `arg.rs`, `error.rs`, `fill.rs`, macro constructors; the 16 files | none |
| 2 | a. Text identity, `same_row`, `wire` clause, hidden rows, `#[non_exhaustive]`; the two beads sites | #1305, #1308 | `row.rs`, `macros.rs`, `check.rs`, `sc-composer-beads` | 1a, 1b |
| 2 | b. `error_group!` in a new `group.rs` | #1306, #1307 | `group.rs`, its tests | 2a |
| 3 | a. Schemas, catalogs, minimum Rust version, 0.2.0 | #1305, #1310 | schemas, manifests, one existing CI job | 2a |
| 3 | b. Strategies guide, README, compatibility statement | #1309, #1310 | `sc-error/docs`, README | 2b |
| 3 | c. Latest stable Rust for development, CI and release builds | none | toolchain pins and their test | 3a |

**Trial before release.** After wave 3, the reporting team points its build at the phase branch
(`sc-error = { git = ..., branch = ... }`) and tries it. Nothing is published until it accepts. The phase then lands,
and `sc-error` 0.2.0 is published with sc-compose 1.11.0.

### Done when

| Issue | Proof |
|---|---|
| #1303 | A counting-allocator test measures 0 for create, clone, return, drop, `code`, `class`, `severity`. Every existing document test passes unchanged |
| #1304 | The same test measures 0 with two integers, two `&'static str`, two `f64`, and one of each. `i32`, `u32` and `usize` are tested at their limits without a cast; floats are tested including NaN and infinity; a ULID prints its known 26 characters. `size_of` is tested. `details` holds a number, not text |
| #1305 | `DEVICE.LOST` round-trips through the document, schema and catalog. Bad text fails to compile |
| #1306 | A covering group stops compiling when a row is added |
| #1307 | A test crate declares a group over two other crates. A `match` without a wildcard stops compiling when a member is added |
| #1308 | Two rows with equal text at different addresses are equal and hash equally. Both 10.2 tests pass |
| #1309 | Nine sections, all examples compile, linked from the README |
| #1310 | Every box is ticked except the 1.0 promise, which is restated for 0.2; the issue stays open for 1.0 |

**Counting allocations in tests.** This workspace forbids `unsafe`, and a counting allocator needs it. The tests use the
`allocation-counter` crate as a development dependency (the prototype did). Users of `sc-error` never build it.

### Risks

| Risk | Handling |
|---|---|
| Other code silently relied on address identity | All `code()` comparisons in the workspace were listed; only the three in 10.2 involve `shares`, and two of them matter. Consumers get the rule in the upgrade notes |
| Two libraries use one class name for different meanings | `conflicting_classes` reports it (section 6); then decide by code |
| Something in 0.2 proves wrong for a consumer | The trial comes before the release. After it, a breaking fix is a 0.3 that all consumers take together |

## 12. Decisions

**Reporting team:** P1 to P5 accepted. Still to come: acceptance of the trial build.

**atm-core, sc-runtime, sc-observability** (asked by #1310; short replies on the issue): which items you need, what is
missing, and whether anything blocks adoption. Please also confirm the Rust 1.94.1 minimum.

**Owner (Rand), decided 2026-12-24:**

| | Decision |
|---|---|
| D1 | `sc-error` is 0.2.0. 1.0 is a long way off |
| D2 | sc-compose stays 1.11.0. The change is no more breaking than 1.10.0 was, so it uses the same kind of named exception in requirements section 6 |
| D3 | The CLI and wheels are released with the latest stable Rust. The workspace is checked to compile on 1.94.1 (10.2 items 5 and 6) |
| D4 | `allocation-counter` is approved as a test-only dependency |
| D5 | The `ulid` parameter type is included |
