# fgbudget-mcp

The MCP endpoint: `POST /mcp` at the server's root, a route of its own protocol
(`Protocol::Mcp`) beside Actual's and `/api/v1`.

- `POST /mcp` accepts an API key in either credential header or a validated OAuth bearer.
  Public resource metadata advertises the configured issuer, resource URI and scopes.
  The guard rejects ambiguous credentials and cross-origin browser calls.
- The endpoint, in order: `mcp.enabled` (409 `feature-disabled` while off), the key's calls
  this minute (`mcp.calls_per_minute`, then 429), `Content-Type: application/json` (415), then
  the message (`fgbudget-mcp-wire`) and its method.
- Methods: `server/discover` (modern), `initialize` and `ping` (legacy), `tools/list` (the
  tools `fgbudget_tools::offered` gives this key) and `tools/call` (`fgbudget_tools::call` with
  origin `mcp`, the key's id as `origin_ref`, and `mcp.allow_proposals` as the right to
  propose). A tool's refusal is a result with `isError`; an unknown tool is `-32602`; the
  server's own failure `-32603`.
- `refused(error)`: an `ApiError` as a JSON-RPC error without an id, for the guard, the
  router's deadline and this endpoint. A 401 carries `WWW-Authenticate: Bearer`.

Nothing here approves a proposal, and no session or cookie reaches it.
`docs/internal/MCP.md` is the design.
