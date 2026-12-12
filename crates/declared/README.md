# fgbudget-declared

Budgets declared in files (`examples/`) and brought into the server: people, sharing, accounts,
category groups, categories and this month's amounts. The declaration is where a budget
starts and where additions come from; what a person changes afterwards wins and is kept.

- `load(dir, amounts_file, people_file)`: every `*.toml` of `declared_dir` is one budget.
  Strict: unknown fields, duplicate keys or names, names outside Actual's limits and amounts
  for unknown or income categories are refused, each as a `Problem` with file and field path.
- `plan(target, declarations, now)`: the steps (`Action`) a run would take and the rows it
  would leave alone (`Held`), storing nothing. It reads each budget's live copy as it stands,
  through a connection that cannot write, so it may run beside the server that has it open.
- `apply(target, declarations, now)`: logs each step and takes it. It stops at the first
  failure; a second run continues, and a run after a complete one plans nothing.
- `restore(db, declarations, budget, keys)`: forgets that a person deleted those rows.

The server applies at start and once a day; `fgbudget-server declared plan|apply|restore` does
the same from a shell. `apply` refuses while a server holds the data directory.

## People

`owner`, `members` and `[[users]]` come from the budget's file or the people file's
`[budget key]` table, each field from one file only. People stay the declaration's, because
they decide who may open what: a user is created when no user has the `user_name` and is never
changed after, access is only added, a changed `owner` is set and the owner before keeps
access. Names from the people file are private: `PersonName` prints its place in the file.

## Rows

- A budget's `key` gives its file id. A budget deleted on the server is not made again.
- A key stands for one row for good. `declared_rows` in `server.db` keeps the row and what the
  declaration last applied to it: name, group, the key before it, `hidden`, and an account's
  type and budget side. A key without a record adopts a live row of its name, case aside, or
  a row is made. A record written before applied values were kept gets them at its next
  apply, and its row is not touched.
- A declared value is applied only when it differs from the one applied last, so a person's
  rename, move, reorder, hide, close or change of type stays until the files change that
  value. Nothing the files do not mention is deleted or hidden. In a budget no message was
  ever written to, the default expense groups no declared group took are removed.
- A row a person deleted, or merged into another, is remembered as removed: it is not made
  again and gets no amount. `declared restore --budget <key> --row <key>` forgets that (a
  group with the deleted categories under it), as does taking the key out of the files and
  putting it back. A category declared under a removed group waits for the group.
- A step that would take a name another row holds is left out with the rest of its key and
  tried at every run; no person's edit fails an apply. Rows left alone are logged, and one
  standing notice per budget (`declared-rows-held`, keys only) is filed when they change.
- Amounts are for the current month of the server's time zone: set where the budgeted amount
  is zero or unset, and left alone where a person typed another unless
  `enforce_amounts = true`.

Every change is built by `fgbudget-changes` and written by `apply::write::apply_changes`.
