# fgbudget-backup

A snapshot of a data directory that can be taken while the server runs on it.

- `snapshot(Source { data_dir, db }, parent, now)` writes `<parent>/<UTC second>/`:
  - `server.db`: SQLite's `VACUUM INTO` of the open database, one read transaction, no side files.
  - `budgets/<id>/blob.zip`: each budget as a client last uploaded it.
  - `packed/<id>.zip`: each synced budget with every later change, as a client would download
    it now. It is built from the two above, inside the snapshot, the way a restored server
    rebuilds its working copy, so packing it also proves the snapshot restores.
- It is built as `.<name>.partial` and renamed when whole. A snapshot that is there is complete;
  a failed one leaves nothing, and the next run removes what a killed one left.
- No lock is taken, not even a shared one: the database copy is SQLite's, a blob is only ever
  replaced by a rename, and nothing is read from `live/`. If a blob changes while the blobs are
  copied the snapshot starts over, three times at most (`BackupError::Changing`).
- `parent` may not be the data directory or anything inside it except `backups/`
  (`BackupError::InsideData`): inside `budgets/` a snapshot would look like a budget.
- `newest(parent)` and `prune(parent, keep)`: when the last snapshot was taken, and removing
  all but the newest `keep`. Only directories named as this crate names them are touched.

Callers: `fgbudget-server backup --to <dir>` and the worker's `[backup]` job, which writes
under `<data_dir>/backups`. Restoring is in `docs/internal/DEPLOYMENT.md`.
