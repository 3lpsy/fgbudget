# fgbudget-actual-wire

The JSON shapes of the Actual protocol, exactly as clients send and expect them. Field names and
order follow upstream's server; nothing here is fgbudget's own API. Serde only, so it compiles
for wasm.

- `Info`: the answer of `GET /info`. `Info::new(version)` fills upstream's package name and
  description; the version is the Actual release the server advertises, not fgbudget's own.
- `ErrorReply`: `{"status":"error","reason":"<reason>"}`, the body of a failed request, with
  `details` when upstream sends one. `ErrorReply::internal()` is the one upstream sends with a
  500.
- `OkReply<T>`: `{"status":"ok","data":T}`; `Empty` is the `{}` some routes answer as data.
- `account`: `NeedsBootstrap`, `LoginMethodsReply`, `LoginMethod`, `LoginRequest`,
  `LoginRedirect`, `Validated`, and `CallbackQuery` for the OpenID callback.
- `admin`: `User`, `UserRequest`, `UserId`, `IdsRequest`, `Deletions`, `FileQuery`,
  `UserAccess`, `AccessCandidate`, `AccessRequest`, `TransferRequest`. The lists are bare
  arrays, not envelopes.
- `sync`: `FileRequest`, `ListedFile`, `FileInfo`, `FileUser`, `Uploaded`, `OkStatus`,
  `FileKey`: the JSON of the file routes. `POST /sync/sync` itself is protobuf
  (`fgbudget-sync-proto`).

Request types take every field as optional: upstream answers a missing field with its own
reason, so the handler must see it missing.

`docs/internal/COMPATIBILITY.md` lists each route and whether a real client has verified it.
