# fgbudget-webui-view-categories

`/categories`: every group and category of the budget, income last, with this month's
budgeted, spent and balance, the last six months as a sparkline with their average, this
month's transaction count, and marks for hidden, declared, the savings goal and rules. A
stored category or group an Actual client named Uncategorized is marked "Category" or "Group",
so it is not taken for the Budget page's Uncategorized row.

- A group's name leads to its page, `/categories/groups/:id`. A long one is cut after two
  lines here and on Budget; the link's title and the group's page hold all of it.
- Search narrows by category or group name; hidden rows show behind "Show hidden".
- A name leads to the category's page. The row's button opens its sheet (`component-categories`).
- "Reorder" swaps the figures' buttons for up and down arrows. Another group is chosen in
  the category's sheet.

A wide screen lays the rows out as a table; a phone shows the name, one line of figures
and the balance. `rows.rs` builds the rows from five calls, `order.rs` turns a step into
the "before this one" the server takes, and the tests cover both.
