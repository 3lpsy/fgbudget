# fgbudget-recurring-upkeep

The recurring pass over one budget (`docs/internal/RECURRING.md`): one detection scan, the move
of next dates that linked charges have paid, and the notices that say what is new.

- `Upkeep::new(settings)`: one per server. The worker holds it for its recurring step and the
  handlers for `POST /recurring/scan`, so both share what was last seen flagged.
- `Upkeep::keep(db, lease, file, (now, at))`: the pass under a lease the caller holds. Next
  dates move as an Actual client moves them (`fgbudget-changes::advance_schedules`, one read),
  in one emit.
- `Upkeep::keep_file(db, budgets, file_id, (now, at))`: takes the lease itself; a deleted or
  never-synced file is passed over.
- `Kept`: what the scan found and suggested and how many next dates moved.

Notices: `recurring-found` when new suggestions wait (resolved once none do), and
`recurring-price-up`, `recurring-charged-twice`, `recurring-missed` when a flag first shows.
What was seen flagged lives in memory, so a restart costs at most one repeated notice. No bank
text is logged or put in a notice.
