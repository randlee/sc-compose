# Generator diagnostics

This valid declaration is the basis for each independent mistake below.

```rust
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Unknown parameter in a message

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status} {state}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Unused parameter

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Unknown parameter in a hint

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "try {state}";
    B => DEVICE, Error, "other", "";
}
```

## Parameter only between doubled braces

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {{status}}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Unsupported parameter type

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i16, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Undeclared class

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVISE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Text parameter under no_alloc

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Third parameter under no_alloc

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize, extra: u32) => DEVICE, Error, "status {status}, slot {slot}, extra {extra}", "";
    B => DEVICE, Error, "other", "";
}
```

## Non-exhaustive enum match

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
let value: Option<E> = None;
match value { Some(E::A { .. }) | None => {} }
```

## Invalid wire text

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) wire "bad" => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Invalid severity

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Fatal, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Missing semicolon

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", ""
    B => DEVICE, Error, "other", "";
}
```

## Duplicate code

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    A => DEVICE, Error, "other", "";
}
```

## Duplicate wire text

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B wire "A" => DEVICE, Error, "other", "";
}
```

## Name that is generated already

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    ALL => DEVICE, Error, "other", "";
}
```

## Two names with one variant

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    A_ => DEVICE, Error, "other", "";
}
```

## Name of a class

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    DEVICE => DEVICE, Error, "other", "";
}
```

## Constructor name from an older version

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B as b => DEVICE, Error, "other", "";
}
```

## Description given twice

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "", description = "x", description = "y";
}
```

## Details given twice, the first empty

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "", details {}, details { retry: "yes" };
}
```

## Detail parameter that the message shows

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(#[detail] status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Detail parameter that the hint shows

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(#[detail] status: i32, slot: usize) => DEVICE, Error, "slot {slot}", "look up {status}";
    B => DEVICE, Error, "other", "";
}
```

## Unknown marker on a parameter

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(#[details] status: i32, slot: usize) => DEVICE, Error, "slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Class with the name of a constructor

```compile_fail
sc_error::error_codes! {
    classes { DEVICE, b }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Enum after the first code

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    B => DEVICE, Error, "other", "";
    pub enum F;
}
```

## Comment on a code

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    #[no_alloc]
    pub enum E;
    A(status: i32, slot: usize) => DEVICE, Error, "status {status}, slot {slot}", "";
    /// Something else failed.
    B => DEVICE, Error, "other", "";
}
```

## Detail parameter without a type

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    pub enum E;
    A(#[detail] status, slot: usize) => DEVICE, Error, "slot {slot}", "";
    B => DEVICE, Error, "other", "";
}
```

## Class with a generated name

```compile_fail
sc_error::error_codes! {
    classes { ALL }
    A => ALL, Error, "a", "";
}
```

## Code whose variant would be `Self`

```compile_fail
sc_error::error_codes! {
    classes { DEVICE }
    SELF_ => DEVICE, Error, "a", "";
}
```
