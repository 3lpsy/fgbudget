# fgbudget-handlers-proposals

Proposals and the changes they stand for: what `/proposals` answers, and the dispatcher that
applies one budget change. It sits above every other area, since a preview and an approval
reach all of them.

- `proposals`: `post` (a person's or a tool's proposal, previewed against the budget as it is
  and stored; the budget is not touched), `get`, `page`, `counts`, `approve`, `reject`, `bulk`.
  An approval applies only while the budget is as the person saw it, else 409 with the new
  preview; an API key decides only when `proposals.api_keys_may_approve` lets it.
- `budget_changes::execute`: one budget change, validated, refused for a read-only actor, and
  applied on the open budget (`is_ledger`) or through its area's handler. The MCP and
  assistant tools call it.
- `Filing`: the `fgbudget_handlers::filing::ProposalFiling` the server passes to
  `AppState::new`, so received mail and reference jobs file proposals through this crate.
