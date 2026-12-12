# fgbudget-orm

SeaORM entities for `server.db`, the schema in `fgbudget-migrations`, one file per table.

- `user`: an account. `user_name` is the identity the OpenID provider reports and is unique.
  `role` is `ADMIN` or `BASIC`; `is_owner` marks the one server owner.
- `session`: one sign-in. Only the SHA-256 of the token is kept. `expires_at` is `None` for a
  session that never ends.
- `pending_openid_request`: a sign-in that left for the provider: its `state`, PKCE verifier and
  the URL the client asked to return to.
- `file`: a budget file a client uploaded. `group_id` is `None` after a reset until the next
  upload. `deleted` is a soft delete.
- `file_access`: a user other than the owner who may open a file.
- `api_key`: a key a user minted, found by the unique `key_hash`. The key is not stored. A
  revoked key keeps its row with `revoked_at` set.
- `sync_message`: one message of a sync group's log, unique per `(group_id, timestamp)`.
  `timestamp` is the client's string, compared as text. `content` is never decoded here.
- `sync_merkle`: a sync group's merkle trie as the JSON text clients read.
- `live_copy`: the server's peer id in one budget file, and whether the stored blob still holds
  everything the server's live copy does.
- `bank_connection`: a budget file's link to a bank sync provider. `access_url_sealed` is the
  access URL encrypted by `fgbudget-bank-sync`; `status` is `ok`, `needs_reconnect` or `failed`.
- `bank_account_link`: which account at the bank feeds which budget account, unique per
  connection and bank account, with the first day imported, the bank's last balance, when
  the account was given its starting balance and the institution the account belongs to.
- `bank_setup_attempt`: the hash of a setup token the server tried to claim from its
  configuration, so a token is sent to the bridge once.
- `bank_token_claim`: the hash of a setup token that was claimed and the connection its access
  was stored as, so the same token sent again finds that connection.
- `bank_request`: one request sent to the bridge for a connection, kept a day: the rows are
  the connection's rolling request count, the newest its last request.
- `inbox_item`: a finding that waits for a person, unique per file, kind, transaction and
  other id, so the same finding is never opened twice, answered or not.
- `transaction_merge`: one merge of two budget transactions: the kept and absorbed ids, who
  or what merged (`user`, `import`, `inbox`, `rule`), a JSON snapshot of both before it, and
  whether it stands or was split apart.
- `distinct_transaction`: a pair of transactions a person said are not one purchase, stored
  lower id first, unique per file.
- `savings_goal`: per budget file, the category group whose budgeted money counts as saved and
  the monthly target in minor units. fgbudget's own; Actual has no such thing.
- `account_kind`: what kind of account (checking, savings, credit and so on) an account of a
  budget file is. fgbudget's own; Actual's schema only knows on and off budget.
- `declared_row`: the budget row (account, category group or category) a declared key stands
  for in one file, what the declaration last applied to it and whether a person deleted it.
- `declared_notice`: which unapplied declared rows of a file people were last told of.
- `assistant_conversation`: one person's chat with the assistant about one budget, read only by
  that person; `assistant_message`: its messages in order, the person's, the answers and each
  tool step, without the tool's answer.
- `DbConnection` and `begin_write`: the connection type every crate passes, and the write
  transaction (`BEGIN IMMEDIATE`) a read-modify-write must use.

Deleting a user deletes their sessions, API keys and access rows (`ON DELETE CASCADE`). A user who
owns a file cannot be deleted until the file has another owner.
