# fgbudget-actual-orm

SeaORM entities for a budget file, the SQLite database an Actual client downloads. The schema is
upstream's, at the release `fgbudget-actual-migrations` mirrors; nothing here may add to it.

One file per table, with upstream's column names and declared types:

- Budget data: `account`, `transaction`, `category`, `category_group`, `payee`, `rule`, `schedule`,
  `schedule_next_date`, `schedule_json_path`, `zero_budget`, `zero_budget_month`, `reflect_budget`,
  `note`, `preference`, `tag`.
- Id redirects: `category_mapping`, `payee_mapping`. Every category and payee has a row, pointing
  at itself until a merge or delete repoints it.
- Sync state: `message_crdt` (the log), `message_clock` (one row, `id` 1), `message_pending`.
- Bookkeeping: `meta` (`__meta__`), `migration` (`__migrations__`), and the cache tables
  `kvcache` and `kvcache_key`, which are emptied before a file travels.

What the types say:

- Only primary keys are required. Every other column is nullable in the schema, and a row made by
  the first message that names it holds defaults until the rest arrive, so those are `Option`.
- `INTEGER` is `i64`, `REAL` is `f64`, a column declared `BOOLEAN` is `bool`. Flags such as
  `tombstone` are declared `INTEGER` and stay `i64`, `0` or `1`.
- `transaction.description` is the payee id and `transaction.acct` the account id. The readable
  names are aliases of upstream's views, not columns.
- `message_pending.col` is the column `column`: as part of the primary key, the field cannot share
  the name of the entity's `Column` type.
- `message_crdt.value` is declared `BLOB` but holds the encoded value as text. Bind a string: a
  client that reads a blob there cannot decode it.

There are no relations: the schema declares no foreign key that matters, and ids resolve through
the mapping tables.
