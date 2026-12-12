# fgbudget-queries

Every query of `server.db` that is more than one ORM call, and its raw SQL. Each function takes
a connection or a transaction, so a caller can join several in one write.

- `users`, `user_changes`: find, list, count, insert, edit and delete users. Deleting a user
  hands their files to the owner; the owner is never deleted.
- `sessions`: insert, find with the user (enabled users only), delete one or a user's, prune
  expired.
- `pending_requests`: store a sign-in that left for the provider and take it back once.
- `files`, `file_access`: find a file, move its ownership, grant, revoke and list access.
- `file_changes`: store an upload's row, rename, tombstone, and clear the group on a reset.
- `file_lists`: the files a user sees, and who may open each, in two queries.
- `sync_log`: a sync group's message log and merkle trie. `append_sync_messages` is upstream's
  insert-or-ignore: a timestamp already logged is dropped, each new one enters the trie
  (`fgbudget-merkle`), and the pruned trie is stored. Run it in one `begin_write` transaction.
- `live_copies`: the server's peer id per file, and whether its blob is still current.
- `savings_goals`, `account_kinds`: fgbudget's own facts about a budget file, kept beside it:
  the one savings goal of a file, and the kind of each of its accounts.
- `declared_rows`: the budget row each declared key of a file stands for and what was applied to
  it (list, save, delete), and which unapplied rows people were told of.
- `api_keys`: insert (up to `MAX_API_KEYS_PER_USER`), find by hash, list, revoke, touch.
- `bank_connections`, `bank_account_links`: store a connection with its sealed access URL,
  replace the URL, record what a sync attempt found, link and unlink accounts.
- `bank_setup_attempts`: whether a setup token's hash was tried, and remembering one.
- `bank_token_claims`: the connection a claimed setup token became, recorded with its access.
- `bank_requests`: the request budget of a connection. One row per request sent to the bridge,
  counted for 24 hours and deleted after 48, so the count is a true rolling day with no bucket
  edges, in at most two limits of rows per connection.
  `reserve_bank_requests` counts and records in one write
  transaction, all or none, and answers the moment a refused read would fit.
- `inbox_items`: open a finding once (`None` when it was opened before), list and count the
  open ones, rewrite a payload, mark one answered (`false` when it already was), or every
  open one about a list of transactions at once. Retention keeps a dismissed item.
- `transaction_merges`: record a merge or a transfer link with its snapshot, list the standing ones of a row or
  a file, mark one split apart, and delete old ones. `distinct_transactions`: remember,
  forget and list the pairs a person said are not one purchase.
- `notice_pages`, `api_key_pages`, `inbox_pages`: one page of a list by keyset, read one row
  past the page and never by offset or with a count (`page_notices`, `page_api_keys`,
  `page_open_inbox_items`).
- `validate`: the id and name rules every function applies to its input before it queries.
- `recurring_decisions`: decided suggestion fingerprints for a file, excluded before a scan
  applies its suggestion limit.

A broken rule is `QueryError::Invalid`, a duplicate `QueryError::Exists`; anything else is the
database's own error.
