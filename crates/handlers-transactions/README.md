# fgbudget-handlers-transactions

Transactions, the inbox and merges: what `/transactions`, `/inbox` and `/merges` answer. Each
of the three calls the others, so they share a crate.

- `transactions`: `list`, `summary`, `post`, `put`, `delete`, `bulk`, `ignore`, `suggest` (the
  categorizer's category for a form or rows; the model is never asked for a payee or notes)
  and `details` (the long text kept beside a transaction on the server, never synced to
  Actual clients). Lists mark each row's merge and received mail.
- `inbox`: what waits for a person: `get`, `page`, `counts`, `resolve`, `accept`, `bulk`,
  `rescan`. Without the worker an action answers 409 `feature-disabled`; items from before
  it was switched off are still listed.
- `merges`: `candidates`, `merge`, `link_transfer` (and the credit-payment `confirm`),
  `split_apart`, within `AppState::merge`'s limits.

`transaction_data`, `entry`, `bulk::{Loaded, selection, category_targets, category_skips,
write}` and `inbox::inbox_of` are public for the proposals preview.
