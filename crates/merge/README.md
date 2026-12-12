# fgbudget-merge

Stateful merging of budget transactions: the one path that makes two rows one. The automatic
import match (`fgbudget-bank-sync`), the inbox's Merge (`fgbudget-inbox`) and a person's merge
through the API all call it. It has no HTTP routes and authorization is the caller's; every
call runs under the file's lease and writes one emit, so clients see ordinary messages.

- `merge_transactions(.., (kept, absorbed), by)`: the kept row keeps its id and takes the
  fields `fgbudget-merge-policy` gives it; the absorbed row is deleted, and received mail
  tied to it is tied to the kept row in the record's commit. Across accounts only the two
  sides' duplicates of one transfer merge, in the account where both lie.
- `merge_incoming(.., kept, incoming)`: a bank row an import matched to a row the budget
  held. The incoming row never becomes a row; a split-apart inserts it.
- `split_apart(.., id, by)`: undoes the newest standing merge into `id` (or into the other
  half of its transfer): the absorbed transaction is back exactly, the kept one keeps what
  was edited since, and the pair is remembered as not the same.
- `link_transfer(.., (first, second), by, limits)`: two plain rows of two accounts become
  the two halves of one transfer, in one change. Both stay; it is recorded with kind
  `transfer` and `split_apart` of either half makes both plain again.
- `import_twins(..)`: for rows an import added, the row of another account with the
  opposite amount, and whether the pair is certain enough to link without asking.
- `candidates(..)`: what may be merged with a transaction, or linked with it, ranked. `summaries(..)`: how many
  merges each kept row has, for the API's `merged` mark.
- `DistinctPairs`, `remember_not_duplicate`: the pairs a person called different. The inbox
  and the candidates never offer one again; merging one by hand forgets it.
- `bury_revived(..)`: after a client's sync, an absorbed row a late message brought back to
  life is deleted again. Late writes to an absorbed row are dropped, not moved to the kept row.
- `prune_merges(..)`: retention, only for records whose two rows are both gone.

## The record

`transaction_merges` (in `server.db`) holds, per merge: the budget file, its kind (`merge`,
or `transfer` for a link, whose "absorbed" row is the other half and stays), the kept and
absorbed ids, who or what merged (`user`, `import`, `inbox`; `rule` is reserved), when, and a JSON
snapshot of both transactions before the merge, with a split's parts and a transfer's other
half, plus every row as the merge wrote it. The record, a split-apart's state change and the
pair it remembers commit in the same `server.db` transaction as the change's log append
(`Lease::emit_merge`), so a record never stands without its change. `distinct_transactions`
holds the pairs.

Reconciled rows are never merged or split apart, and neither is anything in a closed account:
both would change a balance that was settled.
