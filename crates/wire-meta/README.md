# fgbudget-wire-meta

The envelopes of fgbudget's own API (`/api/v1`), shared by the server and its clients. The Actual
protocol has its own shapes in `fgbudget-actual-wire`; nothing here reaches an Actual client.

- `RequestData<T>`: a request body, `{"data": ...}`.
- `ResponseData<T>`: a response body, `{"data", "errors", "paginator"}`, exactly one of `data` and
  `errors` set. Only a type marked `ResponsableData` can be `T`.
- `ApiError`: the one error, a bag of `field -> [{code, message}]`. Its HTTP status derives from
  the first code that names one (`fgbudget-utils`), else 400. `first()` is the first error by
  field name, for a transport such as MCP that reports one.
- `CursorQuery` (`size`, `after`) and `CursorPage<T>` (`items`, `next`): the one way a list pages.
  `Cursor` is the opaque `next` (a sort key and the row's id as tiebreak), `PageLimits` resolves
  the size a request gets and refuses one above the server's maximum.
- `Pagination` (what a list asks for, `page` 0-based) and `Paginator` (what it reports back): the
  older offset form, kept for the endpoints that still answer it.

Features, both off for wasm: `axum` gives `ApiError` its response, `db` turns a `DbErr` into one
without leaking the driver's message.
