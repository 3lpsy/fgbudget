# fgbudget-handlers

The state every handler shares, the pieces the area crates build on, and the smaller areas of
fgbudget's own API. The larger areas live in `fgbudget-handlers-<area>` crates above this one;
the Actual protocol's handlers are `fgbudget-handlers-actual`.

- `AppState::new(server_version, actual_version, db, data_dir, SignInSettings, filing)`: the
  database, the `Authenticator` and `SignIn` (sessions, the user-creation mode, the sign-in
  rate limit and the OpenID provider, `None` when not configured), `budgets`
  (`fgbudget-open-budgets` over `<data_dir>/budgets`), `bridge` (`with_bridge`: the worker as
  an `fgbudget-worker-api` `WorkerControl`, so no handler builds against `fgbudget-worker`)
  and `filing`, below. The `with_*` methods replace the defaults (scope, pages, cookie, HTTP,
  merge limits, recurring, MCP, proposals, assistant).
- `filing`: `ProposalFiling`, how received mail and reference jobs file proposals. A preview
  reads every area, so `fgbudget-handlers-proposals`' `Filing` implements it and the server
  passes it to `AppState::new`. Also `Proposer`, `log_created`, `proposal_error`, `actor_of`
  and `names`, which several areas share.
- `errors`: budget reads, changes, the registry, the inbox and merges mapped to `ApiError`.
- `paging` (a list's cursor page, sized by `AppState::pages`) and `lookup` (account, payee and
  category names read once per answer).

## Areas here

One folder per resource, one file per verb. A handler takes the state, the authenticated actor
and validated input, and answers a `ResponseData` envelope or an `ApiError`; `fgbudget-routes`
extracts. Budget reads go to the live copy with `fgbudget-actual-queries`, writes are
`fgbudget-changes` builders handed to `emit`. `docs/internal/API.md` is the contract.

- `session`, `settings`, `api_keys`, `mcp_grants`: who is asking, their budgets, members,
  `about`, keys and MCP grants.
- `months` (actual-math's figures, goals, holds, money moves), `accounts`, `reports`.
- `bank`: the worker's bank sync, managed only by the budget's owner or an admin. Without the
  worker a read answers `enabled: false` and an action 409 `feature-disabled`.
- `notices`, `logs`, `activity_log`: what the server reports of itself and of each budget.

A handler asks `fgbudget-guards` what its actor may do. A route is public only when
`docs/internal/COMPATIBILITY.md` lists it so.
