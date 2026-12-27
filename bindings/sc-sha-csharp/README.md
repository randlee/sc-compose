# ScSha

ScSha provides identities for .NET applications targeting `netstandard2.1`
(including compatible runtimes) or `net10.0`. It provides text and composition
hashes as well as item and set identities. Calculate a set identity incrementally:

```csharp
using ScSha;

var item = ScShaHash.CalculateItemHash(new[] { group, type, body });
var total = ScShaHash.AddToSetTotal(ScShaHash.EmptySetTotal(), item.Sha256);
var id = ScShaHash.CalculateSetHash(new[] { header }, total);
// Remove an old item with ScShaHash.RemoveFromSetTotal(total, item.Sha256).
```

The package includes native libraries for Windows x64 and arm64, Linux glibc
x64 and arm64, and macOS x64 and arm64. Alpine Linux and other musl-based
systems are not supported.

A set total is a sum of hashes. It identifies honest data, such as cache and
storage keys. Do not use it for security, or where an untrusted party chooses
the items.
