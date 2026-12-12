# fgbudget-reference

A budget's reference documents in `server.db`: text a person pasted or uploaded, how long it
is used, the passages a model's question may carry, and the jobs run over it. It calls no
model, and reads a budget only for its synced date format. `docs/internal/REFERENCE_DATA.md` has
the design.

- `clean_text`, `clean_title`, `clean_file_name`, `clean_terms`: untrusted text in. Control
  and invisible characters go, line breaks become `\n`, and text over the limit is refused,
  never cut. Only `.txt`, `.csv` and `.tsv` names are taken.
- `Lifespan` (`job`, `until` a day, `forever`) and `DocumentState` (`active`, `expiring`,
  `stale`, `done`). The state is worked out from the lifespan and today on every read, and a
  new lifespan uses a done document again.
- `insert_document` (at most `max_documents` per budget), `find_document`, `update_document`,
  `delete_document`, `count_documents` and `page_documents` (newest first, by state and title,
  never reading the text).
- `passages`, `Query` and `best`: lines grouped at blank lines (400 characters at most), scored
  in Rust by shared payee words, the amount and the day, picked within a character budget.
- `ContextSource::for_budget` reads matching document text one document at a time in a SQLite
  snapshot. It ranks four questions at a time using the budget's synced date format.
  `Shelf::single` is a job's own document.
- `insert_job` (one running per budget), `finish_job` (marks a one-job document done),
  `fail_job`, `interrupt_running` at start, `interrupt_job` for a run that ended unrecorded,
  `document_jobs` and `find_job`.
- `prune_documents`: deletes documents unused for `retention_days`, with their jobs.
