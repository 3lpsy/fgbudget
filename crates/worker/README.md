# fgbudget-worker

The background tasks of bank sync, received mail, the inbox and the recurring pass, and the
place the server builds those services from its settings.

- `Worker::from_config(&config, db, budgets, recurring)`: builds `fgbudget-bank-sync` (when
  `bank_sync.enabled`), `fgbudget-inbox` (always; with the model when `categorizer.enabled`)
  and `fgbudget-mail-intake` (when
  `mail.enabled`, with its model when `mail_ai.enabled`), and takes the handlers'
  `fgbudget-recurring-upkeep` pass (when `recurring.enabled`). With all switches off nothing is
  contacted. Every secret and CA file of a switched-on service is read here, once, so a bad
  one stops the start.
- `worker.bank()`, `worker.inbox()`, `worker.mail()`: the services. They answer whether or not
  the worker runs. The HTTP handlers reach them through `Control::new(worker)`, the
  `fgbudget-worker-api` `WorkerControl` the server hands them. `take_mail_wishes()` hands the server, once, what
  mail asks for: a category change a person approves, or a receipt whose lines add up, offered
  as a split.
- `worker.start()`: the schedule, started only when `[worker] enabled`. Every
  `poll_interval_secs` plus a random part of `jitter_secs` it looks at each budget file, at
  most `concurrency` at once. `WorkerHandle::shutdown()` lets running steps finish.
- `worker.run_now(file)`: one run in the background; `false` when one is already running.
  `worker.request_run(file, now)` is the same with a person's answer: `Started`, `Running`, or
  `Waiting` with the time left. `POST /api/v1/bank-connections/sync` calls it.
- `worker.seed_bank(now)`, once when the schedule starts: claims the configured setup token
  when the budget has no connection, then links the `bank_sync.links` pairs that exist. A
  token's hash is remembered, so a refused one is reported once and never sent again.
- Daily and timed upkeep: `apply_declared(now)` (once per day of `timezone`, so a new month
  gets its amounts), `prune_records(now)` (answered inbox items older than
  `worker.records_max_age_days`, and merge records that old whose two transactions are both
  gone),
  `backup_now(now)` (a snapshot under
  `<data_dir>/backups` every `backup.interval_secs`, pruned to `backup.keep`).
- `worker.features()` (an `fgbudget-activity` `Features`), `worker.status()` and
  `worker.file_status(file_id)`: which optional parts are on, per job whether it is on, how it
  last ran and when it runs next, and the same for one budget file's own steps, in memory only. Every background failure
  goes through `Worker::report` into the log, the status and the notices feed (`notify.rs`).

Standing notices (`attention.rs`) are filed once when a state begins and resolved when it
ends: a bad connection, a refused setup token, a silent model.

`worker.sync_bank_range(file, connection, input, now)` is a person's Sync range: the bank
service's `sync_range` while no run of the file is in flight (else `Busy`), then its possible
duplicates opened in the inbox as a run opens them.

One run of a file, `run_file`: sync each connection that is due and report its near
duplicates, take mail in and read what waits (for the one file mail goes to; its own `mail step
finished` line), keep the inbox, then take the recurring pass when a sync brought rows, the run was requested or a day has passed. A
failed step is logged and counted; the next still runs. A run is one trace and one `run_id`,
and ends in one `worker run finished` line with each step's counts, at debug and without them for
a pass nobody asked for in which no step did anything. A file never has two runs at once, and
the budget is locked only while a step reads or writes it, never while a bank or model is asked.

A connection is due `bank_sync.interval_secs` after its last attempt plus its own fixed part
of the jitter, or `manual_gap_secs` for a requested run. One that needs a reconnect is not
asked until linked again. One that used its day of requests (`simplefin.max_daily_requests`)
is skipped, not failed: "sync now" answers `Waiting`, seeding leaves its pairs waiting, and
the feed gets one `bank-request-limit` notice per budget (`limit.rs`). After a pass that
synced, `feed_notices.rs` files one standing `bank-feed-behind` notice while a linked account's
data at the bridge is behind, and takes it out when none is.

Logs name files, connections and counts, never an access URL, a key, a payee, an amount or a
message. Outbound clients follow no redirect and use no proxy from the environment. Each is built
once here with its service's connect timeout and a total of twice its request timeout
(`build/http.rs`), so a response that is slow to arrive in full is still bounded.
