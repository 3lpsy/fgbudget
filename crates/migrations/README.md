# fgbudget-migrations

The schema of `server.db` and the one way to open it.

- `connect(path)`: opens (creating if needed) the file with WAL, foreign keys on and a 5 s busy
  timeout, then runs every pending migration. The server calls it once at startup.
- `Migrator`: the ordered migration list.

Tables: `users`, `sessions`, `pending_openid_requests`, `files`, `file_access`, `api_keys`,
`sync_messages`, `sync_merkles`, `live_copies`, `declared_rows`, `declared_notices`, `savings_goals`,
`account_kinds`,
`bank_connections`, `bank_account_links`, `bank_setup_attempts`, `bank_token_claims`, `inbox_items`,
`bank_requests`, `transaction_merges`, `distinct_transactions`, the `mail_*` tables and the others
`Migrator` lists. `receipts` and `receipt_attempts` retain the history of the retired receipt intake.
This is fgbudget's own schema, not upstream's `account.sqlite`:
every fact a client can observe has a place, under fgbudget's names.

Rules:

- One file per table, named `mYYYYMMDD_NNNNNN_create_<table>.rs`. A file stays whole whatever its
  length.
- A schema change is a new file that carries existing rows forward. A shipped migration never
  changes.
- Timestamps are written by `queries`, never by a column default: SQLite's `CURRENT_TIMESTAMP` uses
  another text format, and mixed formats break ordering.
