# fgbudget-wire

The request and response types of fgbudget's own API (`/api/v1`), one file per entity, with their
validation. Serde and `validator` only, so it compiles for wasm and the web UI shares it.

- `api`: the prefix and the path templates.
- `session`, `settings`: who is asking, the budgets they may open, members, about.
- `months`, `categories`, `accounts`, `transactions`, `payees`, `rules`, `reports`: one module
  per resource of `docs/internal/API.md`. `*Data` is an answer, `*StoreData` and `*UpdateData`
  are bodies, `*Query` a query string. Dates and months are text (`YYYY-MM-DD`, `YYYY-MM`).
- `pages`: the queries of the lists that page by cursor (`size`, `after` and each list's
  filters); the page itself is `fgbudget-wire-meta`'s `CursorPage`.
- `bulk`: one action for many transactions or inbox items, the reasons a row is skipped, and
  the hard bound of 5000 rows a server's `bulk.max_items` stays under.
- `api_keys`: mint (`read_only` has no default), a key as listed (never the key or its hash) and
  the answer to a mint, the one time the `secret` leaves the server.
- Bodies refuse unknown fields, and so do query structs, which therefore name `budget`.
- `meta`: `fgbudget-wire-meta`, the envelopes these travel in.

The Actual protocol's shapes are not here: they are upstream's and live in
`fgbudget-actual-wire`.
