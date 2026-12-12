# fgbudget-guards

Authorization. A handler asks one of these before it touches what a request names; the answer is
the same on the Actual protocol and on fgbudget's own API, and each words its own refusal.

- `ensure_admin(actor)`: the role is `ADMIN`.
- `ensure_session(actor)`: the request came with a session, not an API key. Minting and revoking
  keys ask this.
- `is_file_administrator(actor, file)` / `ensure_file_administrator`: the file's owner or an
  admin. Sharing, ownership transfer, delete and reset ask this (upstream's owner check), and so do
  the bank endpoints and the `can_manage` a budget carries on fgbudget's own API.
- `is_file_reader(db, actor, file)` / `ensure_file_reader`: an administrator, or a user the file
  was given to. Download, sync and rename ask this (upstream's access check).

Whether a key may write at all is not asked here: a read-only key is refused before any handler
runs, in `fgbudget-extractors`.
