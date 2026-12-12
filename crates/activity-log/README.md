# fgbudget-activity-log

Who did what to a budget through a feature, kept in `server.db` (`activity_log`) so a person
can see afterwards what an assistant, a client or a job was allowed to change.

- `record(db, Entry::new(file_id, Actor::Person, codes::PROPOSAL_APPLIED, subject)
  .by(user_id).with_detail(json!({"kind": "set_category", "affected": 3})))`: the one call a
  feature makes, after the change it describes. It never fails the caller: an entry that
  cannot be stored is logged.
- `Actor`: `person`, `api_key`, `assistant`, `mcp`, `mail`, `reference`, `server`.
- `codes` holds every stable action code; add one there, never inline.
- `subject` is the id of what was acted on. `detail` is a JSON object of ids, kinds and
  counts; a key that names a credential is dropped and a detail over 4 KiB is replaced by
  `{"truncated": true}`.
- `prune(db, days, now)` deletes entries older than `activity_log.retention_days`.

Never put a payee, a note, an amount, an account name or mail text in an entry.
