# Error document `sc-error/1`

`Error::to_json()` is the sole wire writer. Adapters send this text unchanged;
`Error::fields()` is the shared reader for text presentations and getters.
The JSON Schema 2020-12 definition is [`error-1.json`](../schema/error-1.json).

| Key (in wire order) | Value |
| --- | --- |
| schema | `sc-error/1` |
| code | Stable declared uppercase identifier, including product prefixes such as `BEADS_` |
| class | Effective class, including any explicit override |
| severity | `error`, `warning` or `info` |
| message | Occurrence text, without repeating source text |
| details | Object; typed payloads and occurrence fields, in insertion order |
| hints | Occurrence guidance in attach order, then the rendered row hint |
| cause | Nearest-first array; nested shared errors are complete documents |

An ordinary cause has `message`. An I/O cause also has `kind` and `os_error`
(an integer or null). A nested `sc_error::Error` carries its own schema, code,
class, severity, message, details, hints and cause. The outer chain stops at
that nested error; its document contains the remaining chain exactly once.

Detail values include null, signed/unsigned integers, booleans, finite JSON
numbers, Unicode text, lists and objects. Object keys can be static or owned.
`Finite::new` rejects NaN and infinity before a float enters a document.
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

The `conformance` feature supplies `full_failure`, `MARKERS`, `assert_complete`
and `assert_equal` for adapter tests. Conformance compares the entire document byte-for-byte with the reference.
Consumer tests may check exact reference fragments under their expected keys. Normalize only known environmental text before comparing surfaces;
do not drop fields or compare markers as whole-document substrings.

See [`surfaces.rs`](../examples/surfaces.rs) for library, CLI, Python and HTTP
representations. Python and HTTP output is illustrative wire text, not a live
binding or server implementation. Each adapter owns its class-to-status map.
