# fgbudget-webui-view-transactions

`/transactions` and `/accounts/:id`: the register, initially newest first under a heading per day.

- The filter row: search (payee, notes, amount), account, category, "Needs a category" and
  "Uncleared". It scrolls sideways on a phone. A page about one account pins the account and
  shows its balance above the list.
- `/transactions?needs=category&from=YYYY-MM&to=YYYY-MM` opens on the rows that need a
  category in those months, with the period as one more chip a press removes. The month's
  Uncategorized row and the report link here.
- Sort by transaction date, last category change or signed amount in either direction.
  Category-change headings use local days and put unknown history last. Amount order shows a flat list.
- The server filters, orders and pages; "Show more" adds the page behind the last row
  (`use_paged_list`), and a write reloads as many rows as are shown.
- A press on a row opens it in the shared sheet (`component-transactions`) to edit, split or delete;
  the shell's add button opens the same sheet empty.
- `SelectBar` of `component-transactions` selects rows (Select, a hold, Ctrl or Cmd with a press,
  Shift for a run, all shown, or all the filter matches) and changes them in one write: set
  category, payee or cleared, delete, or merge exactly two. The toast that follows undoes it. The category filter is the kit's
  searchable `Picker`.

`filters.rs` turns the row into a `TransactionQuery`, and the tests cover that.
