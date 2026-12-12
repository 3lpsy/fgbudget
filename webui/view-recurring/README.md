# fgbudget-webui-view-recurring

`/recurring` and `/recurring/:id`: subscriptions and bills over the budget's schedules
(`docs/internal/RECURRING.md`), through `RecurringApi`.

- The summary band: what the active items cost a month and a year, what falls due in 7 and
  in 30 days, and how many need a look.
- Breakdown ranks active schedules by weekly, monthly or yearly average and separates expenses, income, transfers and unavailable estimates.
- Upcoming: what falls due in the next 30 days, overdue first, with the item's flags; the
  first six until "Show all".
- Suggestions, while any wait: a tick per row, Confirm and Dismiss with the ticked count, a
  sheet that lists what the decision does, then a toast with Undo. Edit opens one as a new
  item to adjust before it is confirmed.
- The items: search and a status filter answered by the server, Scan and Add, rows grouped
  by status, a table from 1280px. The list grows by 50 behind its cursor as its end is reached
  (`ListCount` and `use_paged_list`).
- One item: its figures, the pencil for the edit sheet, the "..." menu (pause or resume,
  cancel or reactivate, delete after a question), its price changes and its charges, paged.
- The add and edit sheets share `draft.rs`: amounts are typed without a sign and take the
  item's, a payment unless it came in as money received; an edit sends only what changed.
- A server with recurring items off says so and offers nothing else.

`words.rs` and `draft.rs` are pure; `tests.rs` covers them and the paging.
