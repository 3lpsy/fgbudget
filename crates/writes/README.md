# fgbudget-writes

What every service that changes a budget on the server's own initiative shares: the one write
call and the clock conversions around it. Bank sync, the inbox and received mail use it; none
of them touches the group log or the live copy any other way.

- `apply_changes(lease, file, changes, now)`: applies `sync_core::Change`s built by
  `fgbudget-changes` through the file's lease (`Lease::emit`): messages stamped by the
  server's clock, appended to the group log and its trie, then committed to the live copy,
  where clients find them at their next sync. An empty list writes nothing. Returns the
  number of messages.
- `live_file(db, id)`: the file row and its `FileId`, or `FileError::NotFound` for a file that
  is deleted or waits for an upload.
- `local_day(zone, at)`: the calendar day a moment falls on in the configured `timezone`. It is
  the one place "today" comes from: the API, the worker, bank sync, the inbox, received mail
  and the declared budgets all date through it, never through UTC or the host's zone.
- `now_of(zone, at)`: a `changes::Now` from wall time and that day. `millis_of(at)`: the
  milliseconds the registry takes. `day_of`, `naive_day`: between `chrono::NaiveDate` and a
  budget's `Date`. `Tz` is re-exported for the settings that carry the zone.

A caller holds the lease from its first read to its last write, so what it read is what it
changes. Builders read rows an earlier change of the same call added only after that change
was applied: a payee an import creates is applied before the transactions that carry it.
