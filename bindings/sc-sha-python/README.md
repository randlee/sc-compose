# sc-sha Python adapter

This package is a thin maturin/PyO3 adapter over the published `sc-sha` Rust
crate. It exposes the same two operations and delegates hashing and manifest
framing to Rust.

File input is explicitly bytes so callers cannot accidentally select a
platform-dependent encoding. Decode text as UTF-8 before passing it.

## Set identities

Replace one item without reading the rest of the set:

```python
total = sc_sha.remove_from_set_total(stored_total, old_item_sha256)
total = sc_sha.add_to_set_total(total, sc_sha.calculate_item_hash([group, kind, new_body])["sha256"])
set_id = sc_sha.calculate_set_hash([collection_id], total)["sha256"]
```

This identity is for honest data such as cache and storage keys; do not use it
for security or where an untrusted party chooses the items.
