# fgbudget-router

The app as one axum `Router`, built from three tables and nothing else: `fgbudget-actual-routes`
(the Actual protocol, at the root), `fgbudget-routes` (fgbudget's own API, under `/api/v1`) and
`fgbudget-mcp` (`POST /mcp`, at the root).

- `routes()`: the Actual, Budget, Assistant and MCP route tables in registration order.
- `router(state)`: every route, wrapped outermost first in
  1. the concurrency limit: at most `http.max_concurrent_requests` are handled; more wait.
  2. the request log: method, route template, status and duration under one `request_id`, which
     the response also carries as `x-request-id`, plus the user once known. Never the raw path
     or the query string, which can carry values.
  3. compression (`compressed`): gzip or brotli for an answer of a compressible type
     (`is_compressible_type`: JSON, text, wasm, SVG) of `http.compression_min_bytes` or more.
     A budget download and a sync answer are neither, so they pass as they are.
  4. `Cache-Control: no-store` on every answer that set no policy of its own.
  5. panic catching: a panicking handler answers upstream's 500 body
     (`{"status":"error","reason":"internal-error"}`) instead of dropping the connection.
  6. the JSON body limit, `http.max_json_body_bytes`; a route's own `body_limit` replaces it.
  7. per route, the time limit (`deadline.rs`): `http.request_timeout_secs`, or
     `http.long_request_timeout_secs` for a `Pace::Long` route. Past it the answer is 503, the
     API's envelope under `/api/v1` and `{"status":"error","reason":"timeout"}` on Actual
     routes (upstream has no such answer; its clients treat any non-200 as a failed request).
  8. per route, the guard: a route whose `access` is not `None` runs only with an actor on the
     request (`fgbudget_extractors::identify`). A read-only API key passes `Access::Read` routes
     only. A handler cannot opt out, because the guard is added where the route is registered.
     Under `/api/v1` the guard also reads the web UI's session cookie and holds a request that
     rides on it to the forgery check; a refused stale cookie is cleared in the answer. Actual
     routes never read it. `/mcp` takes only an API key as `Authorization: Bearer` and refuses
     a request whose `Origin` is another site's, before the key is looked up.
- A refusal is worded for the route's protocol: upstream's `{"status":"error",...}` on Actual
  routes, fgbudget's envelope under `/api/v1`, a JSON-RPC error without an id at `/mcp`.
- Actual routes answer with and without a trailing slash, as Express does. A path under
  `/api/v1` that no route answers gets the API's 404, not the web UI.
- `catch_panics`: exported so the server can wrap its own fallback the same way.

The guard reads the peer address, which `fgbudget-listener` puts on every request; under
`axum::serve`, use `into_make_service_with_connect_info::<SocketAddr>()`. Tests use
`MockConnectInfo`.

Tests in `tests/` drive the real router in process on a temporary database, signing in at a small
OpenID provider on loopback (`tests/it/support`). `tests/it/account.rs` walks the route table: every
route that is not public must refuse a request without a token. `tests/it/api_session_cookie.rs`
is the session cookie: set, read, refused cross-site, cleared. `tests/it/api_pages.rs` and
`tests/it/api_pages_server.rs` walk every list that pages by cursor (`tests/it/support/pages.rs`).
`tests/it/mcp_protocol.rs` is MCP in both eras and its refusals; `tests/it/mcp_access.rs` walks every
tool for an admin, a member, a read-only key, a stranger and a feature switched off.
