# Error document `sc-error/1`

`Error::to_json()` is the sole wire writer. Adapters send this text unchanged;
`Error::fields()` is the shared reader for text presentations and getters.
The JSON Schema 2020-12 definition is [`error-1.json`](../schema/error-1.json).

| Key (in wire order) | Value |
| --- | --- |
| schema | `sc-error/1` |
| code | The code's stable text: one or more upper-case segments joined by dots, such as `ERR_IO` or `DEVICE.LOST`. Each segment starts with a letter |
| class | Effective class, including any explicit override |
| severity | `error`, `warning` or `info` |
| message | Occurrence text, without repeating source text |
| details | Object; attached fields in insertion order, then typed parameters, then the row's static details |
| hints | Occurrence guidance in attach order, then the rendered row hint. Empty when there is none: the row has no hint, or the code was chosen at run time and its hint needs values |
| cause | Nearest-first array; nested shared errors are complete documents |

An ordinary cause has `message`. An I/O cause also has `kind` and `os_error`
(an integer or null). A nested `sc_error::Error` carries its own schema, code,
class, severity, message, details, hints and cause. The outer chain stops at
that nested error; its document contains the remaining chain exactly once.

A typed parameter of a row appears in `details` under its own name. Integers
are numbers, `bool` is a boolean, `str` is text, and `ulid` is its 26 characters.
An `f64` is a number. JSON has no NaN or infinity, so those three values appear as the
text `"NaN"`, `"inf"` and `"-inf"`; a reader of a float detail must allow for
that. A field attached with the same key replaces the typed value, and a typed value
replaces the row's static detail. A parameter without a type appears in the text only,
and one marked `#[detail]` in the details only.

An integer can be larger than 2^53. A reader that holds every number as a double, such as
JavaScript, rounds it.

An adapter that turns codes into identifiers cannot use a dotted code as a name.
Read `code` as text.

Detail values include null, signed/unsigned integers, booleans, finite JSON
numbers, Unicode text, lists and objects. Object keys can be static or owned.
`Finite::new` rejects NaN and infinity before an attached float enters a document.
A repeated detail key replaces the value at its first insertion position.
Attaching a typed detail also retains its typed Rust read through `detail`.

Standard detail keys used by the libraries are `argument` (name, expected,
given), `path`, `location`, `include_chain`, `attempted_paths`, `allowed_roots`,
`extraction`, `diagnostics`, and `output_check`. Position fields are null when
unknown. A location's original source line takes precedence over an expanded
render line; its include chain appears separately under `include_chain`.
`Error::io(path, source)` always carries the affected path and the original
I/O cause. There is no path-free `From<std::io::Error>` conversion.

Standard codes are ERR_INTERNAL, ERR_ARGUMENT, ERR_IO and ERR_USAGE. Their
catalog hints are neutral; an adapter may append an occurrence hint naming
its own flag or route. A caller can override message text without changing
the code. The standard catalog lives in `docs/errors/sc-error.errors.json`.

The `conformance` feature supplies `full_failure` for adapter tests. Conformance compares the entire document byte-for-byte with the reference.
Consumer tests may check exact reference fragments under their expected keys. Normalize only known environmental text before comparing surfaces;
do not drop fields or compare markers as whole-document substrings.

A 0.2.x release may add optional keys to the document and the catalog. It does not
remove, rename or retype one. Readers must ignore keys they do not know.

Each adapter owns its class-to-status map.
