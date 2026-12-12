# fgbudget-logging

Tracing setup for the `fgbudget-server` binary. Native only.

- `init()` installs the subscriber and the panic hook. Call it first, before configuration is
  read, so a configuration error is logged like any other. Until `configure` it writes JSON at
  `info`.
- `configure(format, level)` applies the `[log]` settings.
- One event is one record: its message, its own fields and the fields of every span it happened
  in. That is how a line inside a request carries the request's `request_id`.
- Standard error gets one line per record, JSON or text. JSON keeps the fields flat beside
  `timestamp`, `level`, `target` and `message`. Color is used only for text on a terminal, so a
  collector never sees an escape code.
- An error logged as `error = &err as &dyn Error` keeps its whole cause chain.
- The HTTP stack's own records are capped at `warn`. `RUST_LOG` replaces the whole filter.
- A panic becomes one `error` record with its location and a backtrace.

- `buffer()` is the ring of recent records the Logs page reads: bounded by count and by bytes
  (`log.buffer_events`, `log.buffer_bytes` through `LogBuffer::set_limits`), oldest out first,
  in memory only. `LogBuffer::search(query, page, size)` answers newest first;
  `LogBuffer::page(query, before, limit)` does the same from a record's `seq`, one past `limit`.
- `feed(capacity)` queues every record from then on for one reader (`fgbudget-log-store`),
  after redaction. Offering never waits: a full queue drops the record and counts it
  (`Feed::take_dropped`). `unfed(work)` keeps what `work` logs on this thread out of the
  feed, for the reader's own failures. `page_in` and `search_in` read the buffer in either
  order; `LogQuery::until_ms` ends a range.
- Redaction is enforced here, before a record is printed or buffered: a field whose name
  holds `token`, `secret`, `password`, `authorization`, `cookie`, `key` or `headers` as a word, or
  `access_url` anywhere, is dropped (`is_denied_field`). A name ending in `_id` or `_prefix` stays.
- `FIELDS` is the dictionary of every field the server logs; a test walks the workspace's
  `tracing` macros against it. `docs/internal/LOGGING.md` prints it with the level policy.

Log structured fields with a lowercase message. Redaction is by field name only: never log a
session token, an API key, a query string, a request body or anything read from a budget in a
message or under another name.
