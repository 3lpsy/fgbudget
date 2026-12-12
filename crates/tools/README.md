# fgbudget-tools

The tools an MCP client (`crates/mcp`) and the assistant call, with no transport of their own.

- `catalog()`: every `Tool` in a fixed order, budget reads first, then the proposal tools and the direct writes. Each tool provides its effect class
  (`Read`, `Propose`, or `Write`) and a closed-object JSON Schema.
- `offered(state, caller)`: the tools this caller may use now. A tool whose feature is off is
  left out, and the propose tools are offered only to a `Caller` whose `is_proposer()` holds
  (its transport allows proposals and its key is not read-only) while proposals are on.
- `call(state, caller, name, arguments)`: `Err(Unknown)` for a name not in the catalog, else
  an `Outcome`: `Done` (an object of at most `MAX_ANSWER_BYTES`), `Refused { code, message }`
  with the house's codes (`too-large` for an answer past the bound), or `Failed`.
- A call checks its arguments against the same `schema::Prop` list that renders the schema,
  authorizes the budget as `BudgetScope` does, checks the feature and the caller's right, then
  hands the route's own wire type to the API's handler. No SQL and no budget logic here.
- A propose tool files a pending proposal through
  `fgbudget_handlers_proposals::proposals::post::handle_from`, with the caller's origin. Nothing here approves, rejects or applies a proposal.
- Direct writes require an explicit budget, a personal MCP grant with write consent, and
  `mcp.allow_writes`. Grants issued with transaction-only consent keep their four original
  tools. New consent covers the other budget operations. Domain handlers enforce ownership
  and feature settings on both execution paths.
- Every call logs `tool called` and, once the budget is known, writes `tool.called` to the
  activity log: the tool, its class, the outcome, the refusal's code, the origin's reference
  and the proposal's id. Never an argument or an answer.

`docs/internal/MCP.md` is the design.
