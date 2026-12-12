# fgbudget-webui-view-category-group

`/categories/groups/:id`: one category group.

- The head: the group's name with Expense or Income and the Declared marks, the month (the
  budget's own, with a switcher) and the month's budgeted, spent and balance, each the sum
  of the group's categories. The income group shows what it received.
- For someone who may write: Edit group (rename, hide, delete; a delete goes back to
  `/categories`), New category with this group chosen, and one step up or down among the
  expense groups.
- Its categories as a table: name (a link to the category's page), budgeted, spent and
  balance for the month, hidden ones dimmed.
- Twelve months of plan against spent for the whole group (`component-plots`).
- The group's transactions for the month, the twelve months or all time, with their count
  and sum. The rows and the selection bar are the Transactions page's own
  (`component-transactions`).

`figures.rs` adds the month up, `order.rs` says where a step goes and `period.rs` holds the
query; the tests cover the three.
