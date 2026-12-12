# fgbudget-handlers-payees

Payees: what `/payees` answers.

- `list` and `page`: the payees a person can pick, with the category a rule always gives each
  (`fgbudget_handlers_rules::payee_categories`). Transfer payees stand for accounts and are left
  out.
- Writes: `post`, `put`, `merge`, `delete`. Two payees never share a name, case aside: the API
  finds payees by name.
