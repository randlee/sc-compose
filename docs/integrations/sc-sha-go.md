# Consuming `sc-sha-go`

The released Go module path is:

```text
github.com/randlee/sc-compose/bindings/sc-sha-go
```

The generated package import path is:

```text
github.com/randlee/sc-compose/bindings/sc-sha-go/go/sc_sha_go
```

Release tags use the Go submodule convention:

```text
bindings/sc-sha-go/v<version>
```

The module bundle contains generated UniFFI Go code, the matching C header,
conformance fixtures, and one static Rust library selected for the target:

| OS | Go architecture | Rust target | Library |
| --- | --- | --- | --- |
| Linux | amd64 | `x86_64-unknown-linux-gnu` | `libsc_sha_go.a` |
| macOS | arm64 | `aarch64-apple-darwin` | `libsc_sha_go.a` |
| Windows | amd64 | `x86_64-pc-windows-gnu` | `libsc_sha_go.a` |

Consumers use a target-specific release bundle directly. They do not need a
Cargo checkout, `go generate`, `LD_LIBRARY_PATH`, or a manually installed Rust
library. The Go module source is hosted in the repository, but native static
libraries are release assets and are intentionally not committed to the Git
tag. Therefore `go get` alone is not a complete installation.

Unsupported targets and missing or mismatched libraries fail during build with
a diagnostic naming the target and the supported remediation.

Install a released target bundle in a consumer module. Replace `v1.7.0` with
the desired release and choose the asset matching the consumer host:

```sh
go mod init example.invalid/my-consumer
module='github.com/randlee/sc-compose/bindings/sc-sha-go'
version='v1.7.0'
asset='sc-sha-go-x86_64-unknown-linux-gnu.zip'
bundle="$PWD/.sc-sha-go"
mkdir -p "$bundle"
curl --fail --location --output "$bundle/bundle.zip" \
  "https://github.com/randlee/sc-compose/releases/download/$version/$asset"
unzip -q "$bundle/bundle.zip" -d "$bundle/module"
go mod edit -replace "$module=$bundle/module"
go get "$module/go/sc_sha_go@$version"
```

The release asset contains `go.mod`, generated Go source, conformance
fixtures, the matching C header, and exactly one target-native static library.
The `replace` points at the extracted release bundle; it is not a Cargo
checkout or a second implementation.

The generated package exposes concrete manifest types. This complete example
uses the ordered two-node vector from `testdata/conformance-v1.json`:

```go
package main

import (
    "fmt"
    scsha "github.com/randlee/sc-compose/bindings/sc-sha-go/go/sc_sha_go"
)

func main() {
    fileHash, err := scsha.CalculateHash([]byte("hello\r\n"))
    if err != nil { panic(err) }
    fmt.Println(fileHash.Sha256)

    manifest := scsha.ResolvedTemplateManifest{
        Schema: "sc-sha/manifest/v1",
        Nodes: []scsha.ResolvedTemplateNode{
            {Source: scsha.CanonicalSourceLocalPath{Value: "root.md"}, Sha256: "53175bcc0524f37b47062fafdda28e3f8eb91d519ca0a184ca71bbebe72f969a"},
            {Source: scsha.CanonicalSourceLocalPath{Value: "child.md"}, Sha256: "2fa14f53e6b15cac9ac77846c7be87862c2a7e9ec0c6cea319db939317f126ed"},
        },
        Edges: []scsha.ResolvedIncludeEdge{{
            Parent: scsha.CanonicalSourceLocalPath{Value: "root.md"},
            Child: scsha.CanonicalSourceLocalPath{Value: "child.md"},
            Occurrence: 0,
        }},
    }
    compositionHash, err := scsha.CalculateCompositionHash(manifest)
    if err != nil { panic(err) }
    fmt.Println(compositionHash.Sha256)
}
```

The expected composition digest for this fixture is
`80c55ea43eaa4c0453fe189c5aa0bbc1f523b8c66cc23ab990ec0356acd737ac`.

The public API is generated from the pinned UniFFI definition. The original file and composition
operations are:

```go
result, err := scsha.CalculateHash([]byte("hello\r\n"))
if err != nil { /* inspect the typed error */ }

composition, err := scsha.CalculateCompositionHash(entries)
if err != nil { /* inspect the typed error */ }
```

The committed `testdata/conformance-v1.json` vectors are the compatibility
oracle for every operation. Do not duplicate hash logic in Go or edit generated Go
files by hand. Regenerate with the pinned toolchain and run the drift check
when the UniFFI definition changes.

## Set identities

The generated package exposes `CalculateItemHash`, `EmptySetTotal`,
`AddToSetTotal`, `RemoveFromSetTotal` and `CalculateSetHash`, alongside
`CalculateHash` and `CalculateCompositionHash`.

The identity is for honest data such as cache and storage keys. Do not use
it for security or where an untrusted party chooses the items. The caller
tracks the item count and duplicates; adding an item twice counts twice.

Replace one item by removing its previous digest and adding its replacement:

```go
total := scsha.EmptySetTotal()
oldItem := scsha.CalculateItemHash([][]byte{[]byte("group"), []byte("old body")})
total, err := scsha.AddToSetTotal(total, oldItem.Sha256)
if err != nil { panic(err) }

newItem := scsha.CalculateItemHash([][]byte{[]byte("group"), []byte("new body")})
total, err = scsha.RemoveFromSetTotal(total, oldItem.Sha256)
if err != nil { panic(err) }
total, err = scsha.AddToSetTotal(total, newItem.Sha256)
if err != nil { panic(err) }
identity, err := scsha.CalculateSetHash([][]byte{[]byte("collection-v1")}, total)
if err != nil { panic(err) }
fmt.Println(identity.Sha256)
```

Item fields are raw bytes: CRLF is not normalized. Header fields belong to
the set identity. Totals are 32 bytes; invalid totals and malformed item
digests return a typed error with code `SC_SHA_INVALID_DIGEST`.

## Handoff status

sc-dolt and atm-core are consumers, not implementation dependencies of this
crate. They must independently verify the documented module tag, target
matrix, conformance vectors, and typed error mapping before adopting it.
