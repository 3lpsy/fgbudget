# fgbudget-handlers-mail

Received mail: what `/mail` answers, over `fgbudget-mail-intake` on the worker. Off unless the
server takes mail in: reads answer empty, actions 409 `feature-disabled`.

- One file per verb: `get`, `page`, `summary`, `attachment` (served only as a download), and the
  writes `post`, `patch`, `assign`, `create`, `undo`, `delete`, `bulk`, `settings` and
  `rules/` (the mail rules).
- Every write is a signed-in person's or a consented MCP budget writer's; an API key gets 403
  `unauthorized`.
- `wish`: a matched message's follow-up, filed as a proposal through `AppState::filing` or as a
  receipt inbox item. The server's mail task calls `deliver` and `recover`.
- `data` (`service`, `ensure_enabled`, `mail_error`, `log`, `rfc3339`) and `mark_mail` are public
  for `fgbudget-handlers-transactions`, whose transaction details and lists show mail.
