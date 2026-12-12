# fgbudget-text-fold

Text folded for search the way an Actual client folds it, so the web UI and a client find the
same rows: "ecole" and "ÉCOLE" both find "École".

- `fold(text)`: lowercase, canonical decomposition, then the combining accents
  (U+0300 to U+036F) dropped. This is upstream's `NORMALISE`. ASCII only lowercases.
- `register(connection)`: the same fold as the SQL function `fgb_fold(text)` on one SQLite
  connection. `fgbudget-actual-file` registers it on every budget connection it opens.

A search binds `fold(search)` once and asks `instr(fgb_fold(column), ?) > 0`. The user's text
is matched literally, with no LIKE wildcards to escape.

The registration is the crate's one piece of unsafe code: a call to
`sqlite3_create_function_v2` on the handle sqlx locks for it, and a callback that copies its
answer back to SQLite.
