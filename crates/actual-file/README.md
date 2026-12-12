# fgbudget-actual-file

A budget file is what an Actual client downloads: a zip of `db.sqlite`, the budget database in
upstream's schema, and `metadata.json`. This crate creates one, opens one, packs one for download
and unpacks an upload. `docs/internal/PROTOCOL.md` sections 9 and 10 are the reference.

- `create(dir, metadata)`: a new, empty budget as a client builds it: upstream's default
  database, every migration (`fgbudget-actual-migrations`), the views and their hash, and
  `metadata.json`. Returns the database open for writing.
- `open(path, mode)`: an existing database, `ReadOnly` or `ReadWrite`. One connection, a rollback
  journal and no foreign keys, as the web client runs it. Never WAL: the file travels alone.
  `Scratch` is for a copy written once and then packed or discarded: no journal, no sync.
  Every connection gets the search fold `fgb_fold` (`fgbudget-text-fold`); nothing is stored.
- `Metadata`: `metadata.json` with every field upstream documents. Unknown keys are kept in
  `extra` and written after the known ones; a `null` field reads as absent. `id` is required.
- `ensure_views(db)`, `VIEW_SCRIPT`, `view_hash()`: the client's view script, byte for byte, run
  when `__meta__` `view-hash` is not its md5.
- `pack(db, metadata)`, `pack_dir(dir)`: the zip, `db.sqlite` then `metadata.json`, with
  `resetClock` true. Deterministic: fixed entry order, time and mode. `clear_cache(db)` empties
  `kvcache` and `kvcache_key` first, as a client does before it uploads.
- `Clock`, `read_clock(db)`, `write_clock(db, clock)`: the one row of `messages_clock`, a
  timestamp (`fgbudget-hlc`) and a merkle trie (`fgbudget-merkle`), as the JSON text a client stores.
- `write_sync_state(db, metadata, state)`: the self-consistent pack of section 10. `messages_crdt`
  becomes the given log, `messages_clock` the given clock, and the metadata's
  `lastSyncedTimestamp` the clock's timestamp. The caller owns the clock and computes the trie
  over exactly that log; `fgbudget-sync-core` does both.
- `unpack(zip, limits, dir)`: validates an upload and writes its two files into `dir`, or leaves
  nothing. Returns the metadata and how the file's migrations relate to the mirrored release.

What `unpack` refuses, each with its own `UnpackError`:

| Refusal | Rule |
|---|---|
| `TooLarge` | the zip, an entry or both entries over `Limits` (default: the client's 500 MB), or `metadata.json` over 64 KiB |
| `NotZip` | not a readable zip, or an entry the reader cannot inflate |
| `UnsafeEntryName` | a `..` segment, NUL, backslash, drive prefix or leading `/` |
| `UnexpectedEntry`, `MissingEntry` | anything but exactly `db.sqlite` and `metadata.json` at the root |
| `InvalidMetadata` | not a JSON object with a non-empty string `id` and fields of the documented types |
| `Encrypted` | the metadata names an encryption key |
| `NotSqlite`, `WalJournal` | the SQLite header is missing, or says write-ahead log |
| `CorruptDatabase`, `NotBudget` | `quick_check` fails, or there is no `__migrations__` table |
| `Migrations` | a set a v26.10.0 client answers `out-of-sync-migrations` to |

A file behind the mirrored release, or ahead of it by additive migrations only, is accepted and
reported; what to do with it is the caller's decision.

A download is packed in memory, as upstream does. An upload's `db.sqlite` is inflated straight
into `dir` once its 100-byte header passes, so an upload never sits uncompressed in memory and
one that is no database is refused before the rest of it is inflated.
