# ScSha

The `sc-sha` hashes for .NET, for `netstandard2.1` and `net10.0`.

```csharp
using ScSha;

var item = ScShaHash.CalculateItemHash(new[] { group, type, body });
var total = ScShaHash.AddToSetTotal(ScShaHash.EmptySetTotal(), item.Sha256);
var id = ScShaHash.CalculateSetHash(new[] { header }, total);
```

A set total is a sum of hashes. It identifies honest data, such as cache and
storage keys. Do not use it for security, or where an untrusted party chooses
the items.
