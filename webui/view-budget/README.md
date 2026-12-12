# fgbudget-webui-view-budget

`/`: one month of the budget, the month the shell's switcher shows.

- The band: to budget (a press explains it line by line) with Assign, the month's income,
  budgeted and spent, and the savings goal with its bar.
- Breakdown shows the month's positive expense allocations as a group donut or searchable
  category bars. Negative adjustments, net allocated and to budget have separate totals.
  Readers can inspect allocations and open the existing To budget calculation.
- The table: groups with their sums, collapsible, each name leading to the group's page; each
  category with budgeted, spent and balance, and on a desktop last month and the six-month
  average. A press on a budgeted amount edits it in place: Enter saves, Escape leaves it.
- The last row, in no group, is the Uncategorized pseudo category, while the month has
  spending without a category: no budgeted amount and no balance ("none"), a count to file,
  and a name that opens those rows in Transactions. Spent in the band includes it. Money
  received without a category shows beside Income and is in no total. A stored category or
  group that an Actual client named Uncategorized carries a "Category" or "Group" tag.
- A long group name is cut after two lines, never inside a word: on a phone its sums move
  under it when a word would not fit beside them. Its title holds the whole name.
- An overspent balance is boxed and marked "Cover", which opens the move sheet with the best
  source chosen (to budget, else the fullest category).
- Sheets: a category's month (move money, carry overspending), the move, a new group's
  name, the goal. Renaming, regrouping, hiding and deleting a category or group are the
  shared sheets of `component-categories`, opened from here.
- From 1280px a right column shows the first inbox items and the latest transactions.

`logic.rs` holds what is not drawing, and the tests cover it.
