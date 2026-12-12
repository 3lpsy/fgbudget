# fgbudget-notices

The feed of things that went wrong in the background, kept in `server.db` (`notices`) so a
person finds them in the web UI instead of in the log.

- `report(db, Notice::error(Source::BankSync, codes::BANK_SYNC_FAILED, "...").for_budget(id))`:
  the one call any crate makes. It never fails the caller: a notice that cannot be stored is
  logged. `try_report` returns the row or the error.
- A notice with the same source, code and budget that nobody dismissed is updated, not
  repeated: its `count` rises and `last_seen_at` moves. Its read state is left alone.
- `resolve(db, source, code, budget)`: takes a standing notice out of the feed once what it
  says is no longer so. The caller files it once when the state begins, not on every look.
- `is_filed(db, source, code, budget)`: whether one was ever filed and is still kept, dismissed
  or not. A caller that tells people once, such as the month view about a stored category
  named Uncategorized, asks it before filing.
- `Severity`: `info`, `warning`, `error`. `Source`: `worker`, `bank-sync`, `declared`,
  `sync`, `recurring`. `codes` holds every stable code; add one there, never inline.
- The message is for people, in their words: every sentence is in `messages`, what happened
  first and then what to do, and a test keeps the server's own vocabulary out of them. No
  control characters, cut at 500. `with_detail` takes a
  JSON object; every key that names a credential (`fgbudget_utils::is_denied_field`) is dropped
  at any depth, and a detail over 8 KiB is replaced by `{"truncated": true}`.
- A notice for a budget is seen by the people who can open it. One without a budget is the
  server's own and only admins see it.
- `prune(db, retention, now)`: deletes what was last seen before `max_age_days` and what is
  past the newest `max_count`. The server runs it at start and every `notices.retention_interval_secs` (an hour by default).

Never put a token, a payee, an amount or an account number in a message or a detail.
