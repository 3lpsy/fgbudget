# fgbudget-activity

What the server is doing, kept in memory for `GET /api/v1/status` and the Settings page: which
background features are on, and when each job last ran and will run next. No dependencies.

- `Features`: the one list of optional features that are on, which every answer about a switch
  is built from (`about.features`, `/categorizer`, the deprecated `/status` fields). The worker
  fills what it runs (`Worker::features`), `observed(tracing, rum)` adds the rest. Booleans, two
  thresholds and the model's name; never an address, a token or a path.
- `Activity::new()`: one per server, shared through `AppState`. `uptime_secs()` counts from it.
- `declare(job, is_enabled)`: lists a job before its first run, so the page shows it as
  waiting or off instead of leaving it out.
- `started(job, at)`, `finished(job, at, is_ok)`, `scheduled(job, next_at)`: what a job's loop
  calls around each run. Times are Unix seconds.
- `watch(source)`: lists the jobs something else keeps the state of. The server passes the
  worker's own status here, so the worker stays the one place its runs are recorded.
- `jobs()`: every job in the order it was declared, then what each source answers.
- `jobs` (the module) names them: `declared`, `notice-retention`, `proposal-upkeep`,
  `reference-upkeep`, and the worker's `schedule`, `bank-sync`, `mail`, `inbox`,
  `recurring`, `bank-seed`, `declared-daily`, `record-retention` and `backup`.

A restart forgets every run: the state is the process's, not the database's. What must outlive
a restart is a notice (`fgbudget-notices`).
