# fgbudget-webui-apiclient

The `Backend` traits of `fgbudget-webui-model` over HTTP: the client of `/api/v1/` as
`docs/internal/API.md` writes it.

- `HttpBackend<T: Transport>`: one module per section of the API under `resource/`. Bodies go
  out in the `{ "data": … }` envelope; answers come back through `envelope`, which sorts every
  failure status into a `BackendError` by the document's table; a 409 with the code
  `feature-disabled` is `FeatureDisabled`, not a conflict.
- `HttpBackend::from_browser()`: the client the app runs on, over `FetchTransport` (the
  browser's `fetch`, same origin). Requests abort after 75 seconds, or 330 seconds for
  bank-provider and model routes. Assistant stream data restarts the longer idle timer.
  Dropping a request cancels its fetch and body reads. The transport never replays a write.
- The session is a cookie the server sets, which script cannot read; every request goes out
  with `credentials: same-origin` and `X-Fgbudget-Request: 1`. A token arrives in the address
  bar at `CALLBACK_PATH` (`/openid-cb?token=…`) and is removed from the URL and the history
  entry before anything else runs. `session()` trades it once at `POST /session/cookie` and
  drops it; one an earlier version left in `sessionStorage` goes the same way. A 401 anywhere
  falls back to signed out. `with_token` is for a client outside a browser: it names its
  credential in every call.
- `start_sign_in()` notes the page it leaves in `sessionStorage` (`fgbudget.after-sign-in`),
  and the callback lands there. It also notes when it left (`fgbudget.sign-in-start`): a
  callback token is taken only by the tab that began a sign-in in the last ten minutes, so a
  link someone else sends cannot sign this browser into their account. `return_path` decides what may be noted: a path of this
  origin with its query, never `//host`, a backslash, a fragment or the callback itself.
- A `#token=` fragment on any other path is a key offered by a developer or a journey. It is
  traded only after `GET /about` reports `dev_mode`; otherwise it is dropped unsent.
- The chosen budget lives in `localStorage` and rides as `budget=<id>` on every data endpoint.
  `session()` settles which is open: the remembered one while the session still lists it,
  else the server's default, else the first listed.
- `transactions(query, limit)` asks for the newest `limit` a page at a time, following the
  cursor only past one request's size, and answers the cursor it stopped at.
- `PageApi` (`resource/pages.rs`) is one request per call: the `/page` route of a list with
  `size` and `after` as given, answered as `Page<T>`.

`src/tests.rs` and the files under `src/tests/` check the mapping against canned JSON from the
document, with no browser; `src/tests/session.rs` is the cookie trade and `return_path`.
