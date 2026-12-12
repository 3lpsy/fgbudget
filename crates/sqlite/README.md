# fgbudget-sqlite

How every SQLite file the server opens is tuned. The server database and each budget's live
copy are opened in different crates; both pass their connect options through `tuned`, so one
setting covers every file.

- `Tuning`: `synchronous` (`Full` by default), `cache_mib` per connection (8), `mmap_mib` (0,
  off) and `busy_timeout` (5 seconds). `[storage]` in the config sets them.
- `set_tuning(tuning)`: once, at start, before any database is opened. The first setting
  stays; without one the defaults apply, which is what tests run with.
- `tuned(options)`: the connect options with the tuning on them, plus `temp_store = memory`.

What stays with the file that needs it: the server database is WAL with foreign keys on
(`fgbudget-migrations`); a budget file keeps a rollback journal and foreign keys off, as an
Actual client opens it (`fgbudget-actual-file`).

The setting is process-wide on purpose: a budget file is opened in half a dozen places
(install, rebuild, pack, backup), and a parameter through each would only carry the same value.
