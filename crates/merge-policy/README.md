# fgbudget-merge-policy

How two transactions that are one purchase become one row, and how that is taken back. Pure:
rows in (`fgbudget_changes::StoredTransaction`), rows out; no database, no clock, no async.
`fgbudget-merge` reads the rows, calls this and writes the result.

- `combine(kept, absorbed, ..)`: every row a merge leaves different. The kept row keeps its
  id. The bank's facts win for amount, date, imported id and payee and the raw row; cleared
  holds if either was; the person's payee, category and notes win where they hold anything.
  The bank's row is the one with an imported id (of two, the booked one; of none, the kept
  one), and with two bank rows or none the kept row's own payee, category and notes win.
- Transfers: the merged row stays a transfer if either was, linked to the surviving other
  half at the merged amount. Two transfers merge both halves, into the same account only.
- Splits: a split kept row keeps its parts; a plain kept row takes the absorbed split's parts
  as new rows. The parts must add up to the merged amount, or the merge is refused.
- `pairing(kept, absorbed)`: rows in different accounts are merged only as the two sides'
  duplicates of one transfer, in the account where both lie.
- `undo(snapshot, current)`: the split-apart. The absorbed side comes back exactly as the
  snapshot holds it. On the kept side each field the merge wrote goes back unless it was
  edited since: the later edit stays. A kept row deleted since stays deleted and only gives
  the bank's identity back.
- `rank(target, rows, is_distinct, limits)`: the candidates for a merge, likeliest first.
- `link(first, second, payees, ..)`: two plain rows of two accounts, money out and money in,
  as the two halves of one transfer. Each keeps its amount, date and bank identity and takes
  the other account's transfer payee; `unlink(snapshot, current)` takes it back, later edits
  kept. `twins(target, rows, .., text)` ranks the rows that may be that other half:
  high only for the one twin of an uncategorized row whose text `is_transfer_text`.
- `is_transfer_text(text)`: whether a payee or a bank's text reads like a move between two
  accounts. `TRANSFER_WORDS` (transfer, xfer, autopay, auto pay, thank you, epay, e-pay) say so
  on their own; `PAYMENT_WORDS` (payment, pymt, pmt) only beside a whole word that names a
  direction or what is paid (to, from, card, crd, credit, account, acct, ach, online, mobile,
  received); a text with interest, fee or dividend never does. So "Interest Payment" and a
  bare "Payment" are not transfer text, and "Payment to card ending 0042" is.
- `outside_payee(payee, own)`: the X of a bridge's "Transfer to X" or "Transfer from X" when
  X is none of the budget's own accounts, which makes it a plain payee; `is_transfer_payee`
  is `is_transfer_text` without such wording.
- Reconciled rows, parts of a split and starting balances are never merged; `Refusal` says why.

`docs/internal/API.md` states the policy for clients.
