# fgbudget-merkle

The time-keyed hash trie two peers compare to find the messages one of them is missing.
Depends on `fgbudget-hlc`.

- `timestamp_hash(&timestamp)`: MurmurHash3 x86 32-bit, seed 0, over the canonical timestamp
  string. Implemented here; there is no hashing dependency.
- `Trie`: one node with optional children `0`, `1`, `2` and an optional `hash`.
  `Trie::default()` is `{}`, what a server and a client's first clock start from; `Trie::zeroed()` is
  `{"hash":0}`, upstream's `emptyTrie()`. They are different tries: upstream compares hashes strictly.
- `insert(&timestamp)`: XORs the hash into the root and every node on the path. The path is the
  timestamp's minute count in base 3, not padded. Hashes are signed 32-bit, as JavaScript's XOR
  leaves them. Inserting a timestamp twice removes it, so insert only what was newly stored.
- `prune()`: keeps the two greatest children of every node. Run it after each batch, before
  storing or sending.
- `root_hash()`: the XOR of every inserted hash, 0 for either empty trie. Two peers hold the same
  messages when their root hashes agree, however differently pruning shaped the tries.
- `diff(&other)`: `None` when the root hashes agree, otherwise the `Timestamp` to sync from
  (counter 0, node 0), which is at or before the first minute the two tries disagree on.
- `to_json()` and `from_json()`: the text clients exchange, byte for byte what upstream's
  `JSON.stringify` writes: children in digit order, then `hash`, no white space. `Trie` is also
  `Serialize` and `Deserialize` for embedding in the stored clock.

## Stricter than upstream

Reading accepts only an object with the keys `0`, `1`, `2` and `hash`, a hash that is a signed
32-bit integer, and at most 128 levels (serde_json's limit; a real key has 16 digits). Upstream
ignores other keys.

A diff path longer than 16 digits is read as it is. Upstream throws there, which first matters
for timestamps from the year 2051.
