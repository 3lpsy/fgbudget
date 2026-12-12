# fgbudget-log-store

The server's log, kept past a restart: one SQLite file of its own in the data directory
(`logs.db`), never the server database or a budget. Off unless `log.store_enabled`.

- `LogStore::open(path)` creates the file and its schema: one `record` table in arrival
  order and an FTS5 trigram index over the message and the fields.
- `run(store, feed, retention)` starts the writer: it drains the logging crate's `Feed`
  twice a second and writes what it took in one transaction. Records reach the feed after
  redaction, so no credential field is ever stored. The feed is bounded: while the writer is
  behind, records are dropped and counted, and a request never waits. Beside it a pruner runs
  at once and every ten minutes, so the queue keeps draining while a prune takes its time.
- `LogStore::page` and `LogStore::search` read by cursor or by page number, newest or oldest
  first, narrowed by level, target, request, a time range and text, which is looked for in the
  target, the message and the fields. Text of three characters
  or more uses the index; shorter text scans. Both ignore case past ASCII too: the index folds
  it, and the scan spells reversible case changes both ways, since LIKE folds only ASCII.
  Dotless `ı` stays distinct from ASCII `i` and `I` for both short and indexed searches.
- `LogStore::prune(retention, now_ms)` removes records older than `days`, then the oldest
  until the file's used pages fit in `bytes` or no records remain. An empty file still has schema
  and index pages. Over `bytes`, the used pages are read again once the text index is merged,
  since deleted text keeps its pages until then. A batch stops where the oldest records' count
  or their text first reaches its share of the excess, so large old records take few others.
  Every statement that writes is short: it deletes 2,000 records, merges 500 pages of the
  index or frees 1,000 pages at most, so a write waits a fraction of a second for a prune
  and the write-ahead log stays small. After a checkpoint that log is cut back to 16 MiB.

The writer logs its own failures through `fgbudget_logging::unfed`, so they are printed and
buffered but never queued for the store that just failed. Its pool logs no statements and no
slow acquire.

This crate owns its file's schema, so its SQL is raw: every statement is prepared and every
value bound.
