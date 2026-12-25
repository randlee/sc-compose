# sc-error

One error type for every library, driven by codes you declare once. The crate
includes its code generator; applications depend on `sc-error` alone.

## Declare and return an error

```rust
sc_error::error_codes! {
    classes { DEVICE = "The device failed." }
    /// What a device can report.
    #[no_alloc]
    pub enum DeviceError;
    DEVICE_LOST wire "DEVICE.LOST" => DEVICE, Error, "device lost", "Reconnect it.";
    DEVICE_TIMEOUT(status: i32, slot: usize) => DEVICE, Error,
        "status {status} at slot {slot}", "Retry.";
}

fn poll() -> Result<(), DeviceError> {
    Err(DeviceError::DeviceTimeout { status: -7, slot: 3 })
}
fn open() -> Result<(), sc_error::Error> {
    poll()?;
    Ok(())
}

let error = open().unwrap_err();
assert_eq!(error.to_string(), "status -7 at slot 3");
assert_eq!(DeviceError::of(&error), Some(DeviceError::DeviceTimeout { status: -7, slot: 3 }));
assert_eq!(
    error.to_json(),
    concat!(
        r#"{"schema":"sc-error/1","code":"DEVICE_TIMEOUT","class":"DEVICE","severity":"error","#,
        r#""message":"status -7 at slot 3","details":{"status":-7,"slot":3},"#,
        r#""hints":["Retry."],"cause":[]}"#,
    ),
);
assert_eq!(DeviceError::DeviceLost {}.code().wire(), "DEVICE.LOST");
```

A value that programs read and people do not need is marked `#[detail]`. It is in
the details and in the enum, and the message stays as you wrote it:

```rust
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum RefusedError;
    DEVICE_REFUSED(#[detail] status: i32) => DEVICE, Error,
        "The device refused.", "Close the other program.";
}

let error = sc_error::Error::from(RefusedError::DeviceRefused { status: -7 });
assert_eq!(error.to_string(), "The device refused.");
assert!(error.to_json().contains(r#""details":{"status":-7}"#));
```

## Match a group of errors

Use `error_group!` for a small set of codes or for codes declared by several
crates. For one library's codes, its generated enum can carry parameters through
a `?` conversion and read them back with `of()`.

```rust
use sc_error::{Error, standard};

sc_error::error_group! {
    enum ReadError {
        Io = standard::ERR_IO,
        Argument = standard::ERR_ARGUMENT,
    }
}

fn action(error: &Error) -> &'static str {
    match ReadError::of(error) {
        Some(ReadError::Io) => "retry",
        Some(ReadError::Argument) => "ask again",
        None => "pass on",
    }
}

assert_eq!(action(&Error::argument("size", "a number", "big")), "ask again");
assert_eq!(action(&Error::internal("unexpected state")), "pass on");
```

## More

* [Error strategies](docs/strategies.md): declaring, passing on, matching and
  reporting errors, real-time code, versions, secrets, other languages, and moving
  from an error enum.
* [The JSON document](docs/error-document.md) and its [schema](schema/error-1.json).

## Size and allocation

* `Error` is at most 64 bytes on 64-bit targets. So is `Result<(), Error>`.
* A generated enum never allocates. With `#[no_alloc]`, rows that would make the
  shared `Error` allocate are rejected: parameters must be typed and there can be
  at most two. Creating, converting, cloning, matching, writing and dropping that
  error allocate nothing.
* A generated enum is smaller than an `Error`: one with an `i32` and a `usize` is
  16 bytes. Return the enum on a hot path and convert it where the error leaves it.
* Each `with_` method, `message()`, `fields()`, `to_json()` and `{:?}` on an `Error`
  allocates. Calling one is an explicit choice to allocate.

## Compatibility

Within 0.2.x, code that compiles against 0.2.0 keeps compiling, apart from the minimum
Rust version: a 0.2.x release may add functions, macro clauses, parameter types and optional JSON keys, and it does
not change the text of a standard code, the meaning of a JSON key, or the rule that codes are equal when their text
is equal. `Error` stays at 64 bytes or less on 64-bit targets, and creating, cloning and dropping an error with up to
two typed values and nothing attached never allocates. A later 0.3 may break any of this; the changelog names each change.

The minimum Rust version is 1.94.1. The changelog names any change to it.
