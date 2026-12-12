# fgbudget-extractors

How a route receives its input. Each extractor validates what it takes and rejects in the error
shape of its protocol, and no rejection repeats what the client sent.

- `identify(authenticator, access, max_body_bytes, request)`: authenticates a request and puts
  its actor on it. The router runs it before every route that is not public.
  - The credential is the `token` of a JSON object body, else the `x-actual-token` header, else
    `Authorization: Bearer`. The body wins, as upstream reads it. A credential starting `fgb_`
    is an API key and is judged as nothing else; any other is a session token.
  - It is the one place a read-only API key is stopped: such a key passes only a GET or HEAD of
    a route registered `Access::Read`, and a route registered `Access::Ask`, which asks a
    service a question and writes no budget; its handler keeps every side effect from such
    a key. `Access::Write` marks a route that changes something whatever its method.
  - Given a `SessionCookie` (fgbudget's own API only), a request that names no credential
    may ride on the web UI's cookie; one that changes something must then be the UI's own
    (`Refusal::CrossSite`). It refuses with `Refused`: the `Refusal`, and whether the answer
    should take a stale cookie back.
- `SessionCookie`: the web UI's cookie, decided once from the public URL:
  `__Host-fgbudget_session` with `Secure` over https, `fgbudget_session` otherwise, always
  `HttpOnly; SameSite=Strict; Path=/`, for as long as the session and 400 days at most.
  `is_own_request` is the forgery check: `X-Fgbudget-Request: 1`, and `Origin` and
  `Sec-Fetch-Site`, where sent, naming this server and `same-origin`. `is_same_origin` is the
  `Origin` half alone, which `/mcp` holds every request to.
- `header_credential(headers)`: the credential a request names in its headers, unjudged,
  for the one route that judges it itself (`POST /api/v1/session/cookie`).
- `identify_key` authenticates an MCP API key from a single Bearer or X-API-Key header.
  The outer MCP guard checks OAuth credentials and the request's origin.
- `Refusal`: why a request was not let through, with `into_actual()` (upstream's bodies:
  `unauthorized` / `token-not-found`, `token-expired`) and `into_api()` (fgbudget's envelope).
- `Actor`: the authenticated user `identify` left on the request. On a route registered as
  public there is none, and asking for it answers 500.
- `Authenticator`: sessions and API keys behind one `authenticate(credential, client, now)`,
  and the client address a front on loopback names.
- `ClientAddress`: that address, for the public sign-in routes' rate limit.
- `ActualJson<T>`, `ActualQuery<T>`, `ActualError`: input and failure in the Actual protocol's
  shapes. A missing body reads as `{}`, so a handler answers upstream's reason for what it lacks.
- `TextError`: a failure as upstream's `/sync` routes word most of theirs, a status and a bare
  string the client reads as the reason. Only fixed text, never anything a request sent.
- `Body<T>`, `Query<T>`, `ApiKeyId`: fgbudget's own API: the `{"data": ...}` envelope, the query
  string and the `{api_key}` path segment, parsed and validated. `EntityId`, `CategoryId` and
  `MonthSegment` are the `{id}`, `{category_id}` and `{month}` segments.
- `BudgetScope`: the budget a request of fgbudget's own API addresses. `?budget=<file id>`, else
  the configured default when the actor may open it, else the only file they may open, else 409
  `budget-required`. Extracting it asks `guards::ensure_file_reader`; a file the actor may not
  open answers 404, as one that does not exist.
  `BudgetScope::named` authorizes a tool's budget argument the same way.
  `read()` takes the file's `ReadLease` and gives
  a `ReadBudget`: `db()` reads the live copy, `remembered` keeps an answer until the budget
  changes, `locale()` reads its number and date preferences, and `now()` is the request's moment. `open()` takes the file's `Lease` alone and gives
  an `OpenBudget`, a `ReadBudget` (it derefs to one) whose `emit(changes)` is the one way a
  handler writes (`Lease::emit`: log, trie and live copy).
- `ScopeSettings`: the default budget and the zone the server's "today" is taken in.

The peer address comes from `ConnectInfo<SocketAddr>`, which `fgbudget-listener` puts on every
request; under `axum::serve`, use `into_make_service_with_connect_info::<SocketAddr>()`. A
request without it is refused.
