# Phase ad: set identity and C# for sc-sha (#1320)

Owner decisions, 2026-12-24: a 256-bit total with a documented warning; publish `ScSha` on NuGet for six platforms;
`netstandard2.1` as well as `net10.0`; no publish without a passing Windows x64 run of the vectors.
Records: ADR-0018 (amendment), ADR-0020 section 5a, requirements 3.1b and FR-25.5.

## What it is for

A consumer keeps sets of small records and needs one identity per set, equal in every language and independent of order.
Replacing one item must not mean reading the others.

```rust
let mut total = SetTotal::from_bytes(stored);
total.remove(&old_item);
total.add(&calculate_item_hash(&[group, kind, body]));
let id = calculate_set_hash(&[header], &total);
```

## Contract

| Operation | Rust (`sc-sha`) | Interface file (Go, C#) | Python |
|---|---|---|---|
| Hash an item | `calculate_item_hash(&[&[u8]]) -> ItemSha256` | `ItemHash calculate_item_hash(sequence<bytes> fields)` | `calculate_item_hash(fields: Sequence[bytes]) -> dict[str, str]`, `kind` is `item` |
| No items | `SetTotal::empty()` | `bytes empty_set_total()` | `empty_set_total() -> bytes` |
| Add | `SetTotal::add(&mut self, &ItemSha256)` | `[Throws] bytes add_to_set_total(bytes total, string item_sha256)` | `add_to_set_total(total: bytes, item_sha256: str) -> bytes` |
| Remove | `SetTotal::remove(&mut self, &ItemSha256)` | `[Throws] bytes remove_from_set_total(...)` | `remove_from_set_total(...) -> bytes` |
| Hash the set | `calculate_set_hash(&[&[u8]], &SetTotal) -> SetSha256` | `[Throws] SetHash calculate_set_hash(sequence<bytes> header, bytes total)` | `calculate_set_hash(header: Sequence[bytes], total: bytes) -> dict[str, str]`, `kind` is `set` |

**Bytes hashed.** All counts and lengths are 8-byte big-endian. `len+x` is the length of `x`, then `x`.

- Item: `len+"sc-sha/item/v1"`, `0x01`, number of fields, then `len+field` for each.
- Set: `len+"sc-sha/set/v1"`, `0x01`, number of header fields, `len+field` for each, then the 32 bytes of the total.
- Total: big-endian, modulo 2^256.

**Errors.** Rust has none: the types rule them out. In the adapters, a total that is not 32 bytes or an item that is not 64
hexadecimal characters gives `SC_SHA_INVALID_DIGEST`. In Python a value of the wrong type gives `SC_SHA_INVALID_INPUT`.
No code is new.

**Item count and duplicates** belong to the caller. An item added twice counts twice.

## What is proven

Prototype: branch `scratch/phase-ad-sc-sha`, commit `0d2bf58045124809ee42f5034d65ce2b485a421a`, on top of the sc-error code.
The expected values of the 20 new vectors come from a separate Python implementation, not from the Rust code.

| Check (macOS arm64) | Result |
|---|---|
| C# built for `netstandard2.1`, run on the .NET 10 runtime | 34 of 34 vectors pass, no warnings from the library |
| C# built for `net10.0` | 34 of 34 |
| `net10.0` as a Native AOT program | 34 of 34, no AOT warnings |
| `dotnet pack` | both targets and the native library are in the package |
| Go generator with the shared configuration | generates the five functions; not run |
| Rust tests of both crates, `just lint`, Rust 1.94.1 check | pass |

Not proven: anything on Windows or Linux; Python; Go tests with the new vectors.

**One finding.** The generated C# alone does not compile for `netstandard2.1`: that target lacks the compiler type
`IsExternalInit`. A three-line file declares it. The generated code itself is unchanged, so a handwritten binding is not needed.

The C# calls take byte arrays, not spans as the issue suggested; the generator has no span form. Items are small, so
one copy is not worth a handwritten layer.

## Work (wave 2)

| Bead | Work | After |
|---|---|---|
| `set_hash` | Merge the prototype; Rust tests; boundary files | wave 1 code |
| `python_set_hash` | Python functions, stubs, vectors | `set_hash` |
| `go_set_hash` | Regenerate Go, vectors, documentation | `set_hash` |
| `csharp_package` | Test program, workflow for six platforms | `set_hash` |
| `nuget_publish` | Publish workflow, preflight, release documentation | `csharp_package` |

The last four are cut so that Python, Go and C# run at the same time.

### C# package and publishing

`csharp-package.yml` is called by release preflight and by `nuget-publish.yml`, and runs on a pull request that touches the
hash crate or its adapters:

1. `native`, six runners: build the library. Linux uses `cargo zigbuild` for glibc 2.17; Windows links the C runtime
   statically, so no redistributable is needed.
2. `pack`: check that the committed C# matches the pinned generator, put the six libraries under `runtimes/`, pack once.
3. `vectors`, six runners: run the vectors against the packed file for `net10.0`, as Native AOT, and against the
   `netstandard2.1` build.

`nuget-publish.yml` is started by hand on a release tag. Its push job needs all of the above, so a failed Windows x64 run stops
the publish. It signs in with NuGet trusted publishing: no long-lived key is stored.

There is no boundary file for C#: those files check Rust crates, and C# has none. `CLAUDE.md` rule 10 states the limit.

**This stays in our repository.** The shared `sc-publish` kit has no NuGet support, and it is not needed: the kit
already lets a repository add its own preflight workflow.

**Needed from the owner before the first publish:** a nuget.org account, a trusted publishing policy there (repository
`randlee/sc-compose`, workflow `nuget-publish.yml`, environment `nuget`, allowed to publish new packages), and that
account's profile name as the `NUGET_USER` secret of the `nuget` environment. The name `ScSha` was free on 2026-12-24.

## Done when

Every box of #1320's own list holds, `csharp-package.yml` is green on all six platforms on the wave pull request, and the
package is on NuGet with the release.
