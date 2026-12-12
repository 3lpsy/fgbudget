# fgbudget-handlers-actual

The Actual protocol endpoints: what an unmodified Actual client calls, one folder per upstream
group and one file per route, over `fgbudget-handlers`' `AppState`. `fgbudget-actual-routes`
wires them to paths; `fgbudget-routes` reuses `openid::begin_for_web` for `/api/v1/sign-in`.
Replies are `fgbudget-actual-wire` types and refusals carry upstream's status, `reason` and
`details`; `docs/internal/PROTOCOL.md` section 16 lists every answer that differs on purpose.

- `info`, `account` (`needs_bootstrap`, `login_methods`, `login`, `validate`, and the refusals
  `bootstrap` and `change_password`), `openid` (`begin`, shared with `/api/v1/sign-in`,
  `callback`, and the refusals `config` and `fixed`).
- `admin`: `owner_created`, `users`, `access` (list, candidates, grant, revoke, transfer).
- `sync`: `messages` (`POST /sync/sync`), `upload`, `download`, `list`, `info`, `rename`,
  `delete`, `reset`, `get_key`, `create_key`. They refuse with `SyncRefusal`: upstream words
  most `/sync` refusals as bare text. A handler checks the file and the actor, takes the
  file's lease, reads the row again under it, and only then touches the budget.

A handler asks `fgbudget-guards` what its actor may do. A route is public only when
`docs/internal/COMPATIBILITY.md` lists it so.
