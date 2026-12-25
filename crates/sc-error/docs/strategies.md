# Error strategies

How to declare, return, match and report errors with `sc-error`. Each section
gives the recommended strategy, the alternative, and what the alternative costs.
Every Rust example is compiled and run by the crate's tests.

1. [Writing a library](#1-writing-a-library)
2. [Passing errors between crates](#2-passing-errors-between-crates)
3. [Matching errors](#3-matching-errors)
4. [Reporting errors from an application](#4-reporting-errors-from-an-application)
5. [Real-time code](#5-real-time-code)
6. [Versions](#6-versions)
7. [Sensitive data](#7-sensitive-data)
8. [Other languages](#8-other-languages)
9. [Moving from an error enum](#9-moving-from-an-error-enum)

## 1. Writing a library

**Recommended.** Declare the library's errors in one generated enum. Add a code
when a caller would act differently. Put each fact in one place:

| Part | Holds |
|---|---|
| Message | What happened |
| Hint | What to change |
| Details | Values a program reads |
| Source | The underlying error. Do not repeat its text in the message |

```rust
sc_error::error_codes! {
    classes { SETTINGS = "The settings cannot be used." }
    pub enum SettingsError;
    SETTINGS_PORT(port: u32 = "The port in the file.") => SETTINGS, Error,
        "port {port} is out of range", "Use a port from 1 to 65535.";
    SETTINGS_READ(name: str) => SETTINGS, Error,
        "cannot read settings {name}", "Check that the file exists and is readable.";
}

fn port(value: u32) -> Result<u16, SettingsError> {
    match u16::try_from(value) {
        Ok(port) if port > 0 => Ok(port),
        _ => Err(SettingsError::SettingsPort { port: value }),
    }
}

let error = sc_error::Error::from(port(70_000).unwrap_err());
assert_eq!(error.to_string(), "port 70000 is out of range");
assert!(error.to_json().contains(r#""details":{"port":70000}"#));
```

A typed value must be in the message or the hint, so that a forgotten one does not
compile. If only programs need it, write `#[detail]` before it, as in
`DEVICE_REFUSED(#[detail] status: i32)`. It is then in the details and in the enum, and
the text does not change.

**Alternative.** One code with varied text. There is less to declare, but a
caller can tell the cases apart only by reading the message.

## 2. Passing errors between crates

**Recommended.** Return the error unchanged with `?`. Add a hint or a detail if
you know something the reader needs. Use a new code, with the first error as its
source, only when the caller must act differently.

```rust
use sc_error::Error;
use std::path::Path;

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|source| Error::io(path, source))
}

fn load(path: &Path) -> Result<String, Error> {
    let text = read(path).map_err(|error| error.with_hint("Run the setup step first."))?;
    Ok(text.trim().to_owned())
}

let error = load(Path::new("no-such-directory/settings")).unwrap_err();
assert_eq!(error.code(), sc_error::standard::ERR_IO);
assert_eq!(error.fields().hints[0], "Run the setup step first.");
```

There is no conversion from `std::io::Error`, because it would lose the path.
Use `Error::io(path, source)`.

**Alternative.** Wrap the error at every layer. Each layer adds context, but the
code that says what went wrong is buried in the cause chain.

## 3. Matching errors

**Recommended.** Match a library's generated enum with `of()`, then pass
unrecognized errors on in the `None` arm. Use `error_group!` when a set is small
or combines codes from several crates. A kind enum is useful when you need the
same exhaustive code set without occurrence parameters, such as for a table or
a set of codes read from text.

```rust
use sc_error::Error;

mod device {
    sc_error::error_codes! {
        classes { DEVICE = "The device failed." }
        pub enum DeviceError;
        DEVICE_LOST wire "DEVICE.LOST" => DEVICE, Error, "device lost", "Reconnect it.";
        DEVICE_BUSY wire "DEVICE.BUSY" => DEVICE, Error, "device busy", "Wait, then retry.";
    }
}

// DeviceError is generated alongside the two rows above.

fn action(error: Error) -> Result<&'static str, Error> {
    match device::DeviceError::of(&error) {
        Some(device::DeviceError::DeviceLost {}) => Ok("reconnect"),
        Some(device::DeviceError::DeviceBusy {}) => Ok("retry"),
        None => Err(error),
    }
}

assert_eq!(action(device::device_busy()).unwrap(), "retry");
assert!(action(Error::usage("no device named")).is_err());
```

The generated enum has a variant for every row. `pub enum DeviceError kind DeviceKind;`
also generates `DeviceKind`, the same code set without values. A `#[derive(...)]` you add
applies to `DeviceError` only; `DeviceKind` already has `Eq` and `Hash`.
`DeviceError::of(&error)` returns `None` if another library version declared
that code with different parameters; it never guesses values.

A group you publish is a promise. Choose its form by what should happen when it
grows:

| Declare | Use when | When a member is added |
|---|---|---|
| `pub(crate) enum` | You handle errors inside one crate. This is the default | Only that crate's matches change |
| `pub enum` | The set is a deliberate promise to callers | Callers stop compiling: a breaking release |
| `#[non_exhaustive] pub enum` | Callers should match, but the set will grow | Callers keep compiling and reach their `_` arm |
| The consumer's own group | The consumer decides which errors matter | Nothing changes for the consumer |

An open group for callers:

```rust
use sc_error::standard;

sc_error::error_group! {
    /// More members may be added in a minor release.
    #[non_exhaustive]
    pub enum InputError {
        Argument = standard::ERR_ARGUMENT,
        Usage = standard::ERR_USAGE,
    }
}

// In another crate the compiler requires the `_` arm.
fn exit_code(error: InputError) -> u8 {
    match error {
        InputError::Usage => 64,
        _ => 1,
    }
}

assert_eq!(exit_code(InputError::Usage), 64);
assert_eq!(exit_code(InputError::Argument), 1);
```

Adding a code to a library breaks nobody. Adding a row to a public exhaustive
enum breaks every caller that matches it. Mark the enum `#[non_exhaustive]` if
callers should keep compiling as rows are added; they must include a `_` arm.

**Alternative.** Compare single codes: `error.code() == codes::DEVICE_LOST`. This
is right for one special case. For several, nothing tells you which you forgot.

## 4. Reporting errors from an application

**Recommended.** Keep one table from class to exit status or HTTP status. Test
that it covers every class and that no class name has two meanings. Send
`to_json()` unchanged. Turn a panic into an error at the outer boundary.

```rust
use sc_error::{Class, Error, conflicting_classes, standard, uncovered_classes};

mod store {
    sc_error::error_codes! {
        classes { STORE = "The store cannot be used." }
        STORE_FULL => STORE, Error, "the store is full", "Delete old entries.";
    }
}

const EXIT: &[(Class, i32)] = &[
    (standard::INTERNAL, 70),
    (standard::ARGUMENT, 2),
    (standard::IO, 74),
    (standard::USAGE, 64),
    (store::STORE, 75),
];

fn exit_status(error: &Error) -> i32 {
    EXIT.iter()
        .find(|(class, _)| *class == error.class())
        .map_or(70, |(_, status)| *status)
}

// In a test, with every library the application links:
for classes in [standard::CLASSES, store::CLASSES] {
    assert!(uncovered_classes(EXIT, classes).is_empty());
}
assert!(conflicting_classes(&[standard::CATALOG, store::CATALOG]).is_empty());

// At the outer boundary:
let result = std::panic::catch_unwind(|| Err::<(), _>(store::store_full()))
    .unwrap_or_else(|panic| Err(Error::from_panic(panic.as_ref())));
assert_eq!(exit_status(&result.unwrap_err()), 75);
```

Two libraries that use one class name share one class. If they mean different
things, `conflicting_classes` reports the name; decide by code for those errors. To
share a class on purpose, declare it in both with the same description, which must not
be empty. A row can only use a class of its own declaration.

**Alternative.** A table by code. It is finer, and must grow with every code.

## 5. Real-time code

**Recommended.** Put the real-time rows in a `#[no_alloc]` generated enum, use
zero, one or two typed parameters, and attach nothing. The compiler rejects rows
whose conversion to `Error` would allocate. Creating, converting, cloning,
matching, writing and dropping such an error never allocates. Neither does
writing its message to a `fmt::Write` that does not allocate. Test it with a
counting allocator.

Return the enum, not `Error`, from the real-time functions. It is `Copy` and smaller: 16
bytes with an `i32` and a `usize`, where an `Error` is 64. Convert it with `?` where the
error leaves the real-time code. A status that the message should not show is a
`#[detail]` parameter; it does not allocate either.

```rust
use sc_error::Error;

mod audio {
    sc_error::error_codes! {
        classes { AUDIO = "The audio stream failed." }
        #[no_alloc]
        pub enum AudioError;
        AUDIO_LATE(status: i32, frame: usize) => AUDIO, Error,
            "status {status} at frame {frame}", "Use a larger buffer.";
        AUDIO_LOST(status: i32, id: ulid) => AUDIO, Error,
            "stream lost with status {status} (id {id})", "Reopen the stream.";
    }
}

// The `allocation-counter` crate, as a development dependency.
let count = allocation_counter::measure(|| {
    let value = audio::AudioError::AudioLate { status: -7, frame: 480 };
    let error = Error::from(value);
    assert_eq!(error.clone().code(), value.code());
});
assert_eq!(count.count_total, 0);
```

The types are `i32`, `i64`, `u32`, `u64`, `usize`, `f64`, `bool`, `str` (a
`&'static str`) and `ulid`. A ULID lets one occurrence be found again in a log. Your
code creates it and passes its 128 bits; this crate has no clock and no random source.

`message()` allocates when the row has placeholders. To avoid that, write the
error itself: `write!(out, "{error}")`. `fields()`, `to_json()` and `{error:?}` allocate. Call them
off the real-time thread.

**Alternative.** Attach text, hints and details off the hot path. The error says
more, and each attachment allocates.

## 6. Versions

**Recommended.** Depend on `sc-error = "0.2"`. If your library returns `Error`,
re-export the crate, so that your users need no dependency of their own:

```rust
pub extern crate sc_error;
```

Codes are equal when their text is equal, so copies of a library agree:

| Situation | Is the code recognised? |
|---|---|
| Two versions of one library in a build, both using `sc-error` 0.2.x | Yes |
| Several crates that ask for different 0.2.x versions of `sc-error` | Yes. Cargo builds one copy |
| `sc-error` 0.1 or 0.3 beside 0.2 in one build | Not as values: they are different types, so it does not compile. Use the code text and `of_wire` |
| Separately built shared libraries, a C interface, another process | Never pass Rust values. Send `to_json()` or the code text, and use `of_wire` |

```rust
sc_error::error_group! {
    enum Remote { Io = sc_error::standard::ERR_IO }
}

// Text from another process, another language or another version of sc-error.
assert_eq!(Remote::of_wire("ERR_IO"), Some(Remote::Io));
assert_eq!(Remote::of_wire("SOMETHING_NEW"), None);
```

**Alternative.** An exact version, such as `=0.2.0`. Two libraries with different
exact versions cannot be built together.

## 7. Sensitive data

**Recommended.** Keep secrets out of errors. Nothing is redacted: `to_json()`
sends the message, arguments, details, hints and every source. Name the thing, not
its value.

```rust
mod login {
    sc_error::error_codes! {
        classes { LOGIN = "Signing in failed." }
        LOGIN_REFUSED(key_name) => LOGIN, Error,
            "the key {key_name} was refused", "Replace the key {key_name}.";
    }
}

let (key_name, key) = ("deploy", "s3cret");
let error = login::login_refused(key_name);
assert!(!error.to_json().contains(key));
```

Check the source too. An error from an HTTP or database library may carry a URL
with a password in it.

**Alternative.** Redact in the adapter that reports the error. It is easy to miss
a field, and every other adapter must do the same.

## 8. Other languages

**Recommended.** Send the code text and the JSON document. Nothing else crosses
the boundary.

* **C:** return a status, and give the caller the code text and the document.
* **Python:** return either the result or an error value with `code`, `message`,
  `details` and `hints`. Do not raise for a library failure.

```rust
use sc_error::Error;

/// What a foreign caller receives: two strings, no Rust types.
fn exported(result: Result<(), Error>) -> Option<(&'static str, String)> {
    result
        .err()
        .map(|error| (error.code().wire(), error.to_json()))
}

let (code, document) = exported(Err(Error::usage("no input"))).unwrap();
assert_eq!(code, "ERR_USAGE");
assert!(document.starts_with(r#"{"schema":"sc-error/1","code":"ERR_USAGE""#));
```

A code with a dot, such as `DEVICE.LOST`, cannot be a Python attribute or a C
constant name. Keep it as text, or choose codes without dots if you generate names.

**Alternative.** Raise exceptions. This is familiar in Python, but each language
then has its own error shape.

## 9. Moving from an error enum

**Recommended.** Move in one step per crate:

1. Put a generated enum declaration beside the rows. Declare one row for each
   old variant and keep published code text with `wire "OLD.CODE"`.
2. Return the generated enum from functions that report those errors. Use `?`
   where a caller needs the shared `Error` type.
3. Replace old matches with `EnumName::of(&error)`, matching each generated
   variant and its parameters. Read values from the variant instead of a detail map.
4. Delete the old enum and its conversions; the generated declaration now owns
   each code, constructor, variant and message.

```rust
use sc_error::Error;

// Before: enum LinkError { Down, Slow(i64) }
sc_error::error_codes! {
    classes { LINK = "The link cannot be used." }
    pub enum LinkError;
    LINK_DOWN wire "NET.LINK.DOWN" => LINK, Error, "the link is down", "Check the cable.";
    LINK_SLOW(rate: i64) wire "NET.LINK.SLOW" => LINK, Error,
        "the link runs at {rate}", "Lower the load.";
}

fn retry(error: &Error) -> bool {
    match LinkError::of(error) {
        Some(LinkError::LinkDown {}) => false,
        Some(LinkError::LinkSlow { rate }) => rate > 0,
        None => false,
    }
}

assert!(retry(&Error::from(LinkError::LinkSlow { rate: 10 })));
assert_eq!(LinkError::LinkDown {}.code().wire(), "NET.LINK.DOWN");
```

The declaration is row by row: each old variant's name and values appear once
in the generated enum and its matching row. The generated constructor is the
lower-case code name.

What differs from a hand-written enum:

* A variant is named after its code: `LINK_DOWN` gives `LinkDown`, whatever `wire` says.
* A class has no `wire` clause; its name is its text. Classes, codes and constructors
  share one set of names, so a class cannot have the name of a code.
* A value that every old variant carried is declared in every row. Mark it `#[detail]`
  where the published message does not show it.
* The enum has `PartialEq`. Add `#[derive(Eq, Hash)]` if you need them; an `f64` value
  rules them out. `Error` has no `PartialEq`: in tests, compare `error.code()` or
  `LinkError::of(&error)`.

**Alternative.** Keep the enum and convert at the boundary. It is slower to
finish, and the same facts are then declared twice.
