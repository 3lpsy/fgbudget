# fgbudget-file-store

Where a budget file lives on disk. Paths and bytes only: it knows nothing of zips, SQLite or
the server database.

```
<data_dir>/budgets/<file id>/
  blob.zip        the last blob a client uploaded, as sent
  live/           the server's live copy: db.sqlite and metadata.json
  staging/        an upload being unpacked and rebuilt, before it becomes live/
  scratch/        a download being packed
```

- `FileId::parse(value)`: upstream's id rule, `^[a-zA-Z0-9_-]+$`, at most 128 bytes. Every
  function takes a `FileId`, so nothing a request names reaches a path unchecked, and no id
  holds a separator or a dot.
- `FileStore::new(data_dir)`.
- `write_blob(id, bytes)`: a temporary file beside the blob, synced, then renamed over it. A
  crash leaves the old blob or the new one, never part of either. `read_blob(id)`.
- `fresh(id, Area::Staging | Area::Scratch)`: an empty working directory; `discard` removes it.
  `fresh_part(id, area, n)` and `discard_part`: a numbered directory inside one, for callers
  that work on a file at the same time, as shared download packs do.
- `promote_staging(id)`: the staging directory becomes `live/` in one rename.
  `has_live`, `remove_live`, `live_dir`.

Nothing here locks, and the temporary names are fixed or numbered by the caller: one writer
at a time works on a file, which `fgbudget-open-budgets` ensures. File ids differ by case, so the data directory must
be on a case-sensitive file system.
