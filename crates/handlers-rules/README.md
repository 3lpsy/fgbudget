# fgbudget-handlers-rules

Rules: what `/rules` answers, over `fgbudget-rules` for matching and `fgbudget-changes` for
writes. A rule linked to a schedule is shown with that schedule's dates, read through
`fgbudget-handlers-recurring`.

- `list`, `page`, `post`, `put`, `delete`. `problems` names what is wrong with a rule (a
  category that is gone, a conflicting rule) where rules are listed and refuses it where one is
  written.
- For the crates above: `stored_rules` (the live rules, parsed; an unreadable row keeps its id
  so it can be deleted), `listed_rule`, `payee_categories` (the category a rule always gives a
  payee, for `fgbudget-handlers-payees`), `retargeted` (the rule changes a category deletion
  carries, for `fgbudget-handlers-categories`), `Schedules` and `prepare` (a rule write checked
  and built without emitting it, for the proposals preview).
