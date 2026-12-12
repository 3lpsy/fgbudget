# fgbudget-proposals

Changes that wait for a person's approval, stored in `server.db` (`proposals`). This crate is
the stored proposal and its state machine and knows nothing of what an action does: the
action, its preview and what undoes it are JSON the caller made (`fgbudget-handlers-proposals` computes
the preview and applies an approved action through the API's own handlers).
`docs/internal/PROPOSALS.md` has the design.

- `Proposals::new(db, settings)`; `settings.enabled` is `proposals.enabled`.
- `create(Draft, now)`: stores a pending proposal, refused when the budget already holds
  `max_pending` of them. It expires `expire_after` later.
- `claim(file, id, user, now)`: the one conditional update that makes a pending proposal
  `approved`; a second approval finds nothing to claim.
- `applied`, `failed`, `revised`: how a claim ends. `revised` puts it back to pending with a
  new preview and basis, when the budget moved since the preview was made.
- `reject`, `page`, `find`, `pending`.
- `Basis`: the digest of everything a preview rests on. Feed it the action and each row's
  value before; two previews with one digest would change the same things.
- `upkeep(now)`: expires what is past its time and deletes ended proposals older than
  `retention`. `recover(now)` fails what a stopped server left `approved`.

Nothing here writes to a budget.
