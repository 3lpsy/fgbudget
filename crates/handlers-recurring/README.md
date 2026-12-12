# fgbudget-handlers-recurring

Subscriptions and bills over a budget's schedules: what `/recurring` answers. Off unless
`recurring.enabled`; the scan and suggestions come from `fgbudget-recurring-upkeep` on
`AppState::recurring`.

- One file per verb: `get`, `page`, `summary`, `upcoming`, `charges`, `commitments`,
  `breakdown`, `suggestions`, and the writes `post`, `patch`, `delete`, `decide`, `undo`,
  `scan`.
- `data` and `terms`: how an item, its cadence and its schedule terms are shown. `cadence_data`,
  `cadence_of` and `terms::day` are public because `fgbudget-handlers-rules` shows a rule's
  schedule the same way.

Writes are logged in the activity log under the actor's name (`fgbudget_handlers::filing::actor_of`).
