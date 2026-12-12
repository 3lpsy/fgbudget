# fgbudget-changes

The changes fgbudget itself makes to a budget, as an Actual client would make them. Each
builder validates its input, reads the budget where upstream reads it (through
`fgbudget-actual-queries` and `fgbudget-actual-orm`), and returns `Vec<sync_core::Change>`; it
never writes. The caller emits the result with `Budget::emit` and commits it, so every change
reaches clients as ordinary messages. An empty result means upstream would do nothing (closing
a closed account, holding with nothing to budget, deleting a transfer payee).

- Accounts: `create_account` (sort order per kind, transfer payee and mapping, starting
  balance), `rename_account`, `set_account_on_budget`, `close_account` (deletes an empty account; a balance needs a
  `CloseTransfer`), `reopen_account`, `delete_account`.
  `add_starting_balance`: the flagged starting-balance transaction of a first bank sync.
- Groups and categories: create (a category goes first in its group, a group last), rename,
  hide, move (upstream's sort-order shove), delete with an optional transfer category: budgets
  added in every kept month and `category_mapping` forwarded. A new name that reads as a pseudo
  category (`fgbudget-pseudo-category`) is refused; a row that already has one keeps it.
- Payees: create, rename, delete, `merge_payees` through `payee_mapping`.
- Transactions: `add_transactions` (`NewTransaction`, splits as `parts`, transfers by transfer
  payee, and an optional live `schedule` link), `edit_transaction` (`TransactionEdit`), `edit_transactions` (many rows in one change,
  for a bulk action), `delete_transaction`, `split_transaction` and `unsplit_transaction`. A split's parts must add up to its amount exactly; anything else is
  refused rather than stored with upstream's error marker. `set_imported` writes the import
  columns (`financial_id`, `imported_description`, `raw_synced_data`) bank sync records.
- Stored rows, for merging (`fgbudget-merge`): `StoredTransaction` is a row as it is stored,
  deleted or not; `stored_transaction`, `stored_parts`, `stored_between` and
  `stored_on_days` read them, and
  `put_transaction` writes one exactly as given (an insert, or the columns that differ),
  touching no other row. The caller owns the consistency of a split or a transfer.
- Budget: `set_budget_amount`, `set_carryover`, `hold_for_next_month`, `reset_hold`,
  `move_budget`, `cover_overspending` (both append upstream's "Reassigned" note) and
  `budget_from_available` (money to budget into a category, not capped at what is left).
- `reconcile_account`, `create_rule`/`update_rule`/`delete_rule` from serialized JSON, and
  `set_budget_name` (the `budgetName` pref).
- Schedules, as upstream's schedule service writes them: `create_schedule` (`NewSchedule`: the
  rule with its `link-schedule` action, the next-date row, the schedule; a name is unique),
  `rename_schedule`, `set_schedule_completed`, `set_schedule_conditions`, `delete_schedule`
  and `delete_schedules` (rule and schedule), `set_schedule_next_date` (a reset moves the
  base date, an advance only the local one), `advance_schedules` (many advances after one
  read), `link_schedule`, `link_schedules` and `unlink_schedules` (the `schedule` column of
  transactions). The batch builders read once however many ids they take.

Every builder documents the rows it produces. Time comes in as `Now` (milliseconds and the
budget's day), never from the clock, so a build is repeatable. Ids of rows the caller names come
from the caller (`new_id` makes a UUID v4); secondary rows (transfer payees, the other half of
a transfer) get fresh UUIDs. `docs/internal/PROTOCOL.md` section 18 is the reference.

## Proof

`tests/it/vectors.rs` runs every scenario of `tests/vectors/changes.json`, 38 sequences of steps
upstream's client ran on a new budget (`tests/compat/changes`), through these builders and
sync-core on a new budget, and requires every row of the eleven tables a step can touch to
equal what the client left.
