# fgbudget-webui-component-recurring

What pages other than `/recurring` show of recurring items. `view-recurring` has the items
themselves.

- `RecurringCommitmentBlock`: one category's recurring payments in a month, from
  `GET /recurring/commitments/{month}`: what they commit, the bills still due in it, and for a
  writer "Budget it" when less is budgeted, which sets the month's budgeted amount through the
  ordinary cell write. Nothing shows while the server has recurring items off or the category
  has none. The budget's category sheet and the category page show it.
- `TransactionRecurring`: inside the transaction sheet, a link to the item a transaction is
  linked to, or "Make recurring": the cadence chosen in place, and the server takes the payee,
  account, amount and day and links it. A transfer or a transaction without a payee offers none.
- `wanted`, `is_short`, `is_makeable`, `cadence_named`: the arithmetic and parsing behind them, tested on the
  host.
