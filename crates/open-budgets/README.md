# fgbudget-open-budgets

The budgets the server has open. Each file's live copy (`fgbudget-sync-core`'s `Budget`) is
changed only through that file's `Lease`, the write half of an async read-write lock, so a
budget never has two writers and an upload, a sync and a server change of one file happen one
at a time. Readers share the read half through a `ReadLease`.

- `Registry::new(data_dir, db)`: `budgets/` under the data directory (`fgbudget-file-store`)
  and the server database, which holds the group logs. At most `with_capacity` budgets stay
  open between requests (`DEFAULT_CAPACITY` unless set); the least recently used idle ones
  are closed first. `with_idle_close` and `registry.close_unused()` close the ones nobody
  has used for a while.
- `registry.lock(&file_id)`: waits for the file and returns its `Lease`. Waiters get it in
  the order they asked; `registry.queued(&file_id)` counts the holders and those waiting.
- `registry.read(&file_id)`: a `ReadLease`, shared while the copy is open on the row's log and
  not behind. Otherwise its first `budget`, `memo` or `download` takes the file alone, reads
  the row again (`Deleted` when a delete came first) and opens it. A shared download packs in
  a scratch part of its own and, should that fail, packs again alone.
- `lease.budget(file, now)`: the live copy, for reading. Opened lazily. A copy recorded as
  holding the log is taken as it is; any other has the whole group log applied (messages
  already held are skipped), which repairs a copy left behind by a crash. A missing copy is
  rebuilt from the stored blob and the log; so is one that cannot be opened or caught up,
  because the copy is derived data.
- `lease.apply(file, messages, now)`: a batch the log already holds, applied to the copy.
  `lease.log_will_change()` goes before the append: a request dropped between the two leaves
  the copy marked behind, and the next use reopens it from the log, the next push included.
- `lease.emit(file, changes, now)`: the server's own change. The messages go into the group
  log and its trie in one write transaction, which commits before the copy's does.
  `emit_recorded`, `emit_recurring` and `emit_merge` add the server rows the change describes
  (an ignore, a recurring item, a merge record) to that same transaction.
- `lease.stage(zip)`, `lease.store_blob(zip)`, `lease.install(staged, group_id, now)`: an
  upload in three steps, so the caller can refuse it before anything is replaced and store the
  file's row between the blob and the rebuild. The old copy is removed before the new blob is
  written: after a crash the copy is missing, never stale.
- `FreshBudget::build(data_dir, file_id, name)` and `lease.store_new(&fresh, name, owner, now)`:
  a new, empty budget made on the server and stored as a client's first upload is, for the
  declared budgets and `POST /api/v1/budgets`.
- `lease.download(file, now)`: the stored blob while it holds everything the copy does, else
  the copy packed with the whole log inside. Falls back to the blob when packing fails.
- `lease.memo(file, now)`: the `Memo` of the open copy, where a reader keeps what it worked
  out (sums over every transaction, a month's figures) for the next reader. Every `apply`
  and `emit` empties it before writing, and a reopened copy starts with an empty one.
- `lease.close()`: on delete and reset, and after any failed write.

`live_copies` in the server database keeps, per file, the server's node id (made once) and
whether the blob is current. That flag is cleared after the copy's own commit, so a crash in
between leaves a stale blob served once more: what upstream always serves, and the client's
next sync fetches the rest.
It also keeps `log_gap`, the copy's trie root XOR the log's, taken whenever the copy held
the whole log. Both roots are XORs over their messages, so the gap holds while every message
reaches both and breaks when one reached only the log: only then is the log replayed on open.

A file with no sync group (reset, not yet uploaded again) has no live copy: `NeedsUpload`.
