# fgbudget-webui-component-budgets

Which budget is open, and the way to another.

- `BudgetSwitcher {}`: a button with the open budget's name. It opens a sheet that lists every
  budget the person may open (`Backend::budgets`), marks the open one, and takes a name for a
  new one when the sign-in may write.
- Choosing goes through `Api::open_budget`, which tells the backend, asks the session again and
  reloads every page's data. The backend remembers the choice for the next visit.
- The desktop sidebar shows it under the brand; a phone finds it at the top of More.
- It draws nothing while signed out or before the first budget exists; `page-sign-in`'s
  `FirstBudget` covers that.
