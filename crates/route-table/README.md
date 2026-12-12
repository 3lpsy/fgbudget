# fgbudget-route-table

The shape every route table shares. No path is named here: `fgbudget-actual-routes`,
`fgbudget-routes` and `fgbudget-mcp` fill tables of this shape, and `fgbudget-router` builds the
app from them.

- `Route { method, path, protocol, access, body_limit, pace, handler }`: one route.
- `Protocol::Actual`: an Actual client's route, at the root, served with and without a trailing
  slash. `Protocol::Api`: fgbudget's own, under `/api/v1`. `Protocol::Mcp`: the MCP endpoint,
  at the root, an API key only. The router words a refusal by it.
- `access` is `None` for a public route, `Access::Read` for a GET that only reads,
  `Access::Ask` for a route whose handler keeps every write from a read-only key, and
  `Access::Write` for anything that changes state. A read-only API key reaches only `Read`
  and `Ask`.
- `Routes::new(protocol)` starts a table. A route cannot be added without choosing who may
  call it: the builder has one function per kind (`public_get`, `public_post`, `read`, `ask`,
  `post`, `put`, `patch`, `delete`), and each states its method once, so a table cannot name one
  method and serve another. `up_to(bytes)` raises the body limit of the route just added,
  and `long()` gives it the long request timeout (`Pace::Long`): a file or a wait on a bank.
