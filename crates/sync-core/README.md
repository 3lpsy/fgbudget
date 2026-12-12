# fgbudget-sync-core

The server as a sync peer of one budget. It applies messages to the server's live copy with
upstream's semantics, emits messages for the server's own changes, rebuilds the live copy from a
blob and the group log, and packs it for download. It knows nothing of HTTP, users or the server
database: its inputs are a budget database (`fgbudget-actual-file`), messages and wall time.
`docs/internal/PROTOCOL.md` sections 8 to 10 are the reference.

- `Message`: timestamp (`fgbudget-hlc`), dataset, row, column, value (`fgbudget-sync-values`).
  `from_envelope` and `to_envelope` convert the log's `MessageEnvelope`; `to_log` gives the row
  `fgbudget-actual-file` writes. An encrypted envelope is `SyncError::Encrypted`.
- `Budget::open(db, node)`: the live copy with the server's clock. `generate_node_id()` makes
  the 16 hex digits, once per budget; the caller stores them.
- `budget.apply(messages, now)`: one transaction. A message already in `messages_crdt` is
  skipped; one older than the logged value of its cell is logged and counted and changes
  nothing; the rest are written in timestamp order, the first message of a row creating it.
  Every new message enters `messages_crdt` and the trie, and the stored clock merges the
  batch's latest timestamp. `Applied` counts each kind and carries the `prefs` changes;
  `PrefChange::mirror` writes one into a `Metadata`.
- `budget.emit(changes, now)`: `Change::Insert`, `Update`, `Tombstone` (`tombstone` = 1) and
  `SetPref` become messages stamped by the server's clock and applied through the same path.
  The returned `Emission` holds the open transaction: append its messages to the group log,
  then `commit`; dropping it rolls the live copy back.
- `rebuild(dir, log, node, now)`: opens an unpacked blob, replays what the blob had deferred,
  applies the logged messages it lacks and takes over its clock. `Rebuilt` says whether blob
  and log agreed: `blob_only` messages the log lacks, and whether the blob's trie was sound.
  The file must be at the mirrored migration level (`fgbudget-actual-migrations`) first: an
  older one may lack `messages_pending`.
- `pack(budget, metadata, log, scratch)`: the self-consistent download of section 10. The
  packed `messages_crdt` is exactly the log and the trie is computed over exactly the log, so
  every message the trie counts is in the file. `SyncError::LogNotApplied` if the live copy
  lacks a logged message. Checking, hashing and encoding the log run on a blocking thread, and
  the copy's timestamps are read a page at a time, so a long log never holds an async thread.

## Names are validated, values are bound

A message names its table and column, so its `UPDATE` and `INSERT` are built in `src/sql`, the
one module with raw SQL, from a `Table` and a `Cell` that only `Schema` can make. `Schema`
holds the names the database itself reports; a peer's name is only a lookup key, matched as
SQLite matches, and the statement uses the database's own spelling, quoted. Never writable: a
table without an `id` column, views, the `id` column, and tables named `sqlite_*`,
`messages_*`, `__*` or `kvcache*`. Every value is bound. A received message that names
anything else is logged, counted in the trie and kept in `messages_pending`, as upstream keeps
messages from a newer release; the server's own such change is refused before a message is made.

Differences from upstream are listed with their reasons in `docs/internal/PROTOCOL.md`
section 16. `tests/it/vectors.rs` runs `tests/vectors/sync_apply.json`, computed by upstream's
client code (`tests/compat/sync-core`); `tests/it/identifiers.rs` covers hostile names and
`tests/it/round_trip.rs` emit, rebuild and the pack invariant.
