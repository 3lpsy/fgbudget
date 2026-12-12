# fgbudget-actual-migrations

Upstream's client migrations for a budget file, mirrored at Actual `v26.10.0`, so a database this
server builds is the one a client of that release would have migrated itself. It mirrors
upstream's list and nothing else: fgbudget never adds a migration here.

- `MIGRATIONS`: the sixty migrations in order, each with its id (the integer a client stores in
  `__migrations__`), upstream's file name and what it runs.
- `sql/<file>.sql`: upstream's SQL, byte for byte, embedded at compile time. This is the one place
  upstream text is copied, because the statements are the schema. `sql/default-db.sql` is the
  schema and seed rows of upstream's `default-db.sqlite`, the file every new budget starts as.
- `code/`: the six migrations upstream wrote in JavaScript, reimplemented, including the rows three
  of them insert: the default dashboard widgets, the `Main` dashboard page, and the synced
  settings copied out of `metadata.json`.
- `create_default_database(db)`, then `migrate(db, metadata)`: build a new budget database.
  `migrate` also brings an older file forward, applying what it lacks and returning those ids. It
  records each id as the client does, one row after each migration.
- `applied_migrations(db)`: the ids in `__migrations__`.
- `classify(ids)`: the client's `checkDatabaseValidity`. `Current`, `Behind` (ids still to apply)
  or `Newer` (ids from a later release, all above `ADDITIVE_ONLY_CUTOFF`); an error is a file a
  client of this release refuses with `out-of-sync-migrations`.

Rules:

- The connection must be a pool of one. Upstream's scripts open and commit their own transactions,
  and one migration runs `VACUUM`.
- Moving to a new upstream release means copying its new `.sql` files, porting any new `.js`
  migration, and regenerating `tests/vectors/budget_schema.json` from upstream's own code. The
  schema test fails until all three agree.
- Dashboard and page ids are random UUIDs, as in the client, so two new budgets differ there.
