# fgbudget-handlers-categories

Category groups and categories: what `/categories` and `/category-groups` answer.

- Reads: `list_groups`, `usage`, `history`, `group_history`, `top_payees`.
- Writes: `post`, `patch`, `post_move`, `delete` and the group verbs. A deletion with `move_to`
  hands that category the budgets, transactions and rules; without it no rule sets the category
  any more (`fgbudget_handlers_rules::retargeted`). `delete::move_error` is public for the
  proposals preview.
