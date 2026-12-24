# sc-error

One error type for every library, driven by codes you declare once. The crate has
no dependencies.

## Declare and return an error

```rust
mod codes {
    sc_error::error_codes! {
        classes { DEVICE = "The device failed." }
        DEVICE_LOST as device_lost() wire "DEVICE.LOST"
            => DEVICE, Error, "device lost", "Reconnect the device.";
        DEVICE_TIMEOUT as device_timeout(status: i32, slot: usize)
            => DEVICE, Error, "status {status} at slot {slot}", "Retry the call.";
    }
}

let error = codes::device_timeout(-7, 3);
assert_eq!(error.to_string(), "status -7 at slot 3");
assert_eq!(
    error.to_json(),
    concat!(
        r#"{"schema":"sc-error/1","code":"DEVICE_TIMEOUT","class":"DEVICE","severity":"error","#,
        r#""message":"status -7 at slot 3","details":{"status":-7,"slot":3},"#,
        r#""hints":["Retry the call."],"cause":[]}"#,
    ),
);
assert_eq!(codes::device_lost().code().wire(), "DEVICE.LOST");
```

## Match a group of errors

A group is an enum over codes from any crates. The compiler checks that a `match`
handles every member.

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
* These allocate nothing for an error with up to two typed parameters and nothing
  attached: create, clone, return, drop, read the code, class or severity, match a
  group, and write the message with `write!(out, "{error}")`.
* A parameter without a type, a third parameter, and anything added by a `with_`
  method each allocate. So do `fields()`, `to_json()`, and `message()` on a row with
  placeholders.

## Compatibility

Within 0.2.x, code that compiles against 0.2.0 keeps compiling, apart from the minimum
Rust version: a 0.2.x release may add functions, macro clauses, parameter types and optional JSON keys, and it does
not change the text of a standard code, the meaning of a JSON key, or the rule that codes are equal when their text
is equal. `Error` stays at 64 bytes or less on 64-bit targets, and creating, cloning and dropping an error with up to
two typed values and nothing attached never allocates. A later 0.3 may break any of this; the changelog names each change.

The minimum Rust version is 1.94.1. The changelog names any change to it.
