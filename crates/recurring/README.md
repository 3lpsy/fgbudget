# fgbudget-recurring

Subscriptions and bills over a budget's Actual schedules. `docs/internal/RECURRING.md` has the
decisions. Nothing here writes to a budget: it reads, computes and plans, and the caller emits.

- `RecurringSettings`: the `[recurring]` settings.
- `load(server, budget, file_id, today, settings)`: every schedule of the budget as an `Item`,
  in four statements: the schedules with their rules, the accounts, what the server keeps
  beside them, and the transactions linked to them. A schedule with a single date is not
  recurring and is left out.
- `Item`: cadence, expected amount or range, next due date, last charge, status, annual cost,
  monthly equivalent, price changes and flags. All figures are signed minor units, computed
  with integers. `next_due` is the date as a client would show it: once a linked charge dated
  two days before the stored date or later pays it, the first occurrence on or after today.
  `stored_next` is the date the schedule holds.
- `Summary::of(items, today)`, `upcoming(items, today, days)`, `commitments(items, today,
  (first, last))`: the totals, what falls due, and what each category has committed to
  recurring items in a month and what is still due in it. An overdue date falls due once,
  then the dates from today: the ones it passed are not counted.
- `Draft::plan(from)`: the `NewSchedule` an item is created from, with the rule an Actual
  client would write for it.
- `advances(items)`: the schedules whose stored date a paid charge has moved, as upstream's
  `advanceSchedulesService` moves them: not a completed one, one an Actual client posts, or one
  without an open account.
- `scan(server, budget, file_id, (today, now), settings)`: one detection pass. It stores what
  it found as open suggestions, drops open ones it no longer finds and leaves out series a
  schedule already covers. Decided fingerprints and covered series are excluded before the
  suggestion limit is applied.
- `Suggestion::read(row)`: a stored suggestion with the series it holds.

No text of a bank, payee or note is logged from here.
