# fgbudget-worker-api

What the HTTP layer sees of the background worker, so `fgbudget-handlers` and the route crates
never build against `fgbudget-worker` or `fgbudget-bank-sync`.

- `WorkerControl`: the services the worker runs (`bank()` as a `BankService`, `inbox()`,
  `mail()`, `reference()`), `features()`, `file_status(file)`, `request_run(file, now)` and
  `sync_bank_range(file, connection, input, now)`. `fgbudget-worker`'s `Control` implements
  it; the server hands one to `AppState::with_bridge`. Authorization is the caller's.
- `WorkerError`, `RunRequest`, and the job states a status page shows: `Job`, `JobResult`,
  `JobStatus`, `FileJobStatus`, `FileStatus`.

`fgbudget-worker` re-exports every one, so its own code and its callers name them as before.
