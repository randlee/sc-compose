# sc-error

`sc-error` provides declared error codes and one shared error value.

```rust
sc_error::error_codes! {
    classes { STORAGE }
    STORAGE_FAILED as storage_failed(detail) => STORAGE, Error, "{detail}", "";
}

let error = storage_failed("disk is full");
assert_eq!(error.to_string(), "disk is full");
```
