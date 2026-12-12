# fgbudget-mail-intake

Received mail's pipeline (`docs/internal/RECEIVED_MAIL.md`). `Mail` is the one service the
worker and the API share; every write to a message takes its one lock, and model readings
happen outside it.

- `run(file, at)`: the worker step for the budget mail goes to. Takes up to `max_per_run`
  objects from the inbound store (`fgbudget-receipts::store`), admits each by the sender
  allowlist and verdicts from its headers alone, then parses the rest as untrusted input; a
  refused one is kept as `ignored` with its sender and nothing it says. Then reads the pending
  messages oldest first, matches again the messages that wait with `no_match` (`rematch.rs`:
  received within the match window plus 30 days, not read again, and written only when a
  transaction now matches, so a receipt mailed before its bank row is tied to it when the row
  arrives).
- `prune_mail(db, retention_days, at)`: texts and attachment bytes, and refused rows, past
  `retention_days`, for every budget; the worker's daily upkeep runs it whether mail is on.
- `process(file, id, at)`: the first mail rule that holds; ignore, or read with patterns and,
  for what they missed, the model. No amount: the message waits (`no_amount`), or stays
  pending while the model is out of reach (it does not answer an invented receipt either),
  until `max_attempts` failed readings (`model_failed`). With an amount, under the budget's
  lease: one clearly best transaction in the window is a match, several are
  `several_matches`, and none waits with `no_match`. Only `create_for` makes a transaction.
- AI Mail Analysis optionally asks the categorizer using parsed facts and reference context.
  Its category stays on the message. Auto-apply defaults off; when enabled, only clear,
  uncategorized matches above the confidence threshold receive a category automatically.
- A made transaction is uncleared with no imported id, so bank sync's match of an imported
  row to one the budget held joins the two. `undo` deletes it until then.
- A rule's category that differs from a matched transaction's is never written: a
  pending proposal is recorded on the matched message. A notification wakes the server, which
  also scans after restart and retries failed filings.
- A message matched, or made into a transaction, whose reading has line items that add up to
  its amount (`Reading::is_itemized`) sends a `ReceiptWish`: the server opens a `receipt`
  inbox item on that transaction, offering the split by those lines.
- `assign`, `create_for`, `correct`, `paste` and `bulk` are a person's actions. A correction
  that gives a waiting message the amount or the account it lacked decides it again.

Logs carry ids and counts only.
