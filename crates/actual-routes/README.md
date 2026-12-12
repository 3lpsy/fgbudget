# fgbudget-actual-routes

The Actual protocol's paths wired to handlers, one file per upstream group. No logic lives
here: a file names a path, a method, who may call it and the function of
`fgbudget-handlers-actual` that answers it.

- `routes()`: the table (`fgbudget-route-table`), every route `Protocol::Actual`. The groups
  are upstream's: `info`, `account`, `openid`, `admin`, `sync`. The paths are fixed by its
  clients, sit at the root, and the router serves each with and without a trailing slash.
- `body_limit` is set only where a handler reads a raw body: `/sync/sync` (`SYNC_BODY_BYTES`,
  20 MiB) and `/sync/upload-user-file` (`UPLOAD_BODY_BYTES`, 50 MiB), upstream's defaults.

A public route must be listed as public in `docs/internal/COMPATIBILITY.md`.
