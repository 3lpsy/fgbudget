# fgbudget-webui-hook-resource

The one way a view loads data:
`use_backend_resource(|backend| async move { backend.accounts().await })`.

- Runs again after every write made through `Api::run` or `Api::act`, and when a signal read
  in the closure changes (the month, a filter).
- `state()` is `Loading`, `Ready(value)` or `Failed(error)`. A failed reload keeps the last good
  value (`reload_error()` says why), except "not found", which always wins.
- A signed-out answer hands the session back to `provider-backend`, which shows the sign-in page.
- `Loaded { resource, rows, ready }` draws a resource the shared way: a skeleton of `rows`
  first, the error with a retry if the first load fails, else `ready(value)` under the stale
  line when a reload failed.
- `use_paged_list(query, read)` is a list that grows behind a cursor: `PAGE_STEP` rows first,
  then `more()` appends the page behind the last row. A reload after a write, or `restart()`,
  reads as deep as the list is now, at most a server's page per request; a new query starts
  again from the first step. `state()` is the query the rows answer and the rows.
- `use_search()` is a list's search box: `typed` shows each keystroke, `search` changes once
  typing pauses, trimmed, and `clear()` empties both. `use_debounced(typed, settle)` is the
  same pause for a box whose text lands somewhere else, as the transaction filters do.
