# fgbudget-bank-sync-api

What the HTTP layer sees of bank sync, so `fgbudget-handlers` and the route crates never build
against `fgbudget-bank-sync`: a change to the sync rebuilds the sync, the worker and the server,
not the handlers.

- `BankService`: the calls a handler makes (`connections`, `connect`, `reconnect`,
  `disconnect`, `provider_accounts`, `link_account`, `unlink_account`, `export_range`,
  `request_usage`). `fgbudget-bank-sync`'s `BankSyncHandle` implements it; the server hands
  it over through the worker's `Control`. Authorization is the caller's.
- `BankSyncError`, and the types the answers are built from: `ConnectionView`, `LinkView`,
  `ConnectionState`, `InstitutionCount`, `ProviderAccount`, `LinkInput`, `RangeInput`,
  `RangeExport`, `Returned`, `RequestUsage`, and `RangeSynced` for a person's range sync.

`fgbudget-bank-sync` re-exports every one, so its own code and its callers name them as before.
