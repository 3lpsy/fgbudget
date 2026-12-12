# fgbudget-routes

The paths of fgbudget's own API wired to handlers, one file per resource. No logic lives here:
a file names a path, a method and who may call it, extracts the request and calls the
handler that answers it, in `fgbudget-handlers` or its area's `fgbudget-handlers-<area>`.

- `routes()`: the table (`fgbudget-route-table`), every route `Protocol::Api`, which the
  router serves under `/api/v1`: `session`, `months`, `categories`, `accounts`, `transactions`,
  `payees`, `rules`, `reports`, `settings`, `api_keys`, `bank_connections`, `inbox`, `notices`,
  `logs`, `proposals`, `recurring`, `mail` and `mail_rules`.
- A GET that only reads is added with `read`, the one kind a read-only API key reaches;
  anything that changes state with `post`, `put`, `patch` or `delete`.
- A route that reads or writes a budget takes a `BudgetScope` and opens it; a POST that makes
  something answers 201 (`reply.rs`).

The Actual protocol's routes are `fgbudget-actual-routes`. A public route must be listed as
public in `docs/internal/COMPATIBILITY.md`.
