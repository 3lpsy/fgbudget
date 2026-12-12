# fgbudget-webui-view-payees

`/payees`: every payee with how often and when it was last used, and the category a rule
always gives it.

- Search narrows the list as it is typed.
- A press opens a payee to rename or delete it; "New payee" adds one. A name another payee
  has is refused in the sheet. Deleting a payee keeps its transactions.

`sift.rs` holds the search, the usage line and the name check, and the tests cover them.
