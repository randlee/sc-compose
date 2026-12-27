# Phase ae: sc-error generator

Author: arch-comp, 2026-12-25. Records: ADR-0029 D11. Prototype: branch `scratch/phase-ae-sc-error-macros`, commit 204c0892.

## 1. Why

Rand, 2026-12-25: "hexide designs are written panic free when possible. we should aim for compile errors, not panics. I
thought we would build macro generator for this critical function (sc-error). It is important to build a best in class
error handling library which doesn't impose trade-offs/difficulties." And: "make sure the updated design meets the other
requirements as well (no allocations possible)". Rand also decided that it lands before the 1.11.0 release.

This replaces section 5.6 of the [phase ad design](../phase-ad/design.md) ("No procedural macros, no generator") and its
point P1. sc-error stays 0.2.0, which is not published yet.

## 2. What a library author writes

```rust
sc_error::error_codes! {
    classes { DEVICE = "The device failed." }
    /// What a device can report.
    #[no_alloc]
    pub enum DeviceError;

    DEVICE_LOST wire "DEVICE.LOST" => DEVICE, Error, "device lost", "Reconnect it.";
    DEVICE_TIMEOUT(status: i32, slot: usize) => DEVICE, Error, "status {status} at slot {slot}", "Retry.";
}

fn poll() -> Result<(), DeviceError> {                       // the signature names its errors
    Err(DeviceError::DeviceTimeout { status: -7, slot: 3 })
}

fn open() -> Result<(), sc_error::Error> { Ok(poll()?) }     // `?` turns it into the shared error

match DeviceError::of(&error) {                              // and it can be read back, with its values
    Some(DeviceError::DeviceTimeout { status, slot }) => retry(slot, status),
    Some(DeviceError::DeviceLost {}) => reconnect(),
    None => pass_on(error),
}
```

- Each error is written once. The code constant, the constructor `device_timeout(-7, 3)`, the enum variant, its fields, the
  message and the catalog entry come from the row.
- Rows keep the code's name, so a code seen in a log is found in the source by searching for it.
- A code named like a keyword works: `LOOP` has the constructor `r#loop`.
- The enum is optional. All 152 existing rows convert by deleting `as constructor_name`; a script does it.
- `error_group!` stays for a small set of codes, or codes from several crates.
- `enum DeviceError kind DeviceErrorKind;` also makes an enum without values (`Eq`, `Hash`, `ALL`, `of_code`, `of_wire`), for
  sets, tables and text from another process.

## 3. Rules

1. **Allocation is impossible in the generated enum.** Its fields are numbers, `bool`, `&'static str`, `Ulid` or a borrowed
   `&str`. It is `Copy`. It has no method that attaches anything. This holds for any number of parameters.
2. **`#[no_alloc]` extends that to `Error`.** A row whose `Error` would allocate does not compile: a text parameter, or more than
   two parameters. Creating, converting, cloning, matching, writing and dropping such an error allocates nothing.
   The `with_` methods of `Error`, `message()`, `fields()` and `to_json()` still allocate. Each is an explicit call.
3. **No deliberate panic at run time.** The debug check that a message does not repeat its source text is removed. The
   source text is known only at run time, so it cannot be a compile error. Repeated text is harmless.
4. **A mistake in a row is a compile error at the wrong token,** with the fix in the message (section 4).
5. **Values are never guessed.** `of` returns `None` if another version of a library declared the same code with other
   parameters, or with the same parameters in another order.
6. **An `Error` never shows a missing value.** `Error::new(code, args)` leaves the public API; only generated code calls it,
   with the row's own parameters. `Error::from_code(code, message)`, for a code known only at run time, now takes the complete
   message, and leaves out a hint that needs values. The separate text function `sc_error::fill` still marks a missing value as
   `<missing:name>`, because its template can be any string. It never panics.
7. **No third-party code.** `sc-error-macros` uses only the compiler's own `proc_macro` library. sc-error depends on it;
   users depend on sc-error only. It works through a re-export or a renamed dependency.

## 4. Mistakes and what the compiler says

Each was compiled with Rust 1.94.1.

| Mistake | Message |
|---|---|
| Unknown name in a message | `{state}` is not a parameter of A; it has: status |
| Parameter not used | `status` appears in neither the message nor the hint |
| Unsupported type | expected one of i32, i64, u32, u64, usize, f64, bool, str, ulid, or a label in quotes |
| Undeclared class | `DEVISE` is not declared in `classes`; it has: DEVICE |
| Text in a `#[no_alloc]` enum | `name` is text, which allocates; `no_alloc` needs a type such as i32 or str |
| Third parameter in a `#[no_alloc]` enum | A has more than two parameters, which allocates; `no_alloc` allows two |
| A `match` that misses an error | non-exhaustive patterns: `Some(E::B { })` not covered |
| Bad code text, bad severity, missing `;`, one code twice | an error at that token |
| Two codes with one text | `A` already has the text "X.Y"; use `shares A` if that is meant |
| A name the table already uses, or two names with one variant | `ALL` clashes with another generated name; rename it and keep its text with `wire "ALL"` |
| `as constructor_name` left over from 0.1 | expected `=>`; delete `as` and this name, the constructor is the lower-case code name |
| `description` or `details` given twice | expected `description = "..."` or `details { ... }`, each once |

## 5. Results

| Check | Result |
|---|---|
| Allocations in the whole life of a `#[no_alloc]` enum and its `Error` | 0, for 5 rows covering 6 of the 9 types |
| Allocations of an enum value with text and three parameters | 0 |
| Size | two-parameter enum 16 bytes; `Error` 64 bytes, unchanged |
| Workspace tests | 2,362 passed, 0 failed (macOS arm64); the published catalogs are unchanged |
| Separate crate through a re-export, Rust 1.94.1 and 1.101.0 | works |
| Enum over sc-composer's 90 rows | compiles |
| Clean build of a small consumer | 0.8 s |

Not run: Linux and Windows. CI does that in wave 1.

Size of the change: `sc-error-macros` is about 920 lines without its tests. `sc-error/src` loses 160 and the callers lose 3, so
production code grows by about 757 lines. The growth is the cost
of checks that name the wrong token and of the enum with values. The wave review looks for cuts.

## 6. The original requests

| Issue | Requirement | Now |
|---|---|---|
| #1303 | No allocation without arguments | Kept, tested |
| #1304 | Two inline scalars, 64 bytes | Kept; `#[no_alloc]` makes the compiler enforce it |
| #1305 | Explicit code text with dots | Kept |
| #1306 | An enum generated per declaration, with `ALL`, `of`, `of_code` | **Delivered as asked** (`kind`), plus an enum with values |
| #1307 | Scoped subsets; optional `Scoped<T>` | `error_group!` kept. A function can return `Result<T, DeviceError>`, which does what the wrapper was for |
| #1308 | Identity by text | Kept |
| #1309 | Strategies guide | Updated: sections 1, 3, 5 and 9 use the enum |
| #1310 | Agreed surface | Reviewed again by the reporting team, as part of the trial |

## 7. Choice left to each library

Adding a row to a public enum breaks callers that match every case. `#[non_exhaustive]` on the enum avoids that, and callers
then need a `_` arm. The guide says when to use which.

## 8. Work

One build wave, then its review and a fix wave if needed.

| Bead | Content |
|---|---|
| Generator | Merge the prototype. Boundary files and publish order. A `compile_fail` test for each mistake in section 4; the remaining types |
| Guide | README, strategies guide and CHANGELOG upgrade notes, after the generator |

The first release of a new crate on crates.io needs the owner's one-time setup, as `sc-error` did. `sc-error-macros` was free on
crates.io on 2026-12-25.
