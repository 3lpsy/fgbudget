# fgbudget-inbox

The inbox of things that need a person. It has no HTTP routes: `Inbox` is the service the
handlers and the worker call, every call names its budget file, and authorization is the
caller's. Every change to a budget goes through `fgbudget-changes` and
`fgbudget-writes::apply_changes`.

- `inbox(file)`, `counts(file)`: what `GET /api/v1/inbox` and `/inbox/counts` answer.
  `page(file, InboxPage)`: one page of the waiting items, of one kind when asked. Both read
  the items' transactions together, never one statement per item.
- `resolve(file, item, Resolution)`: `categorize` (with `always`, the payee's rule made or moved),
  `split_by_receipt` (parts adding up exactly), `keep_whole`, `reject_receipt`, `merge` (the
  entered transaction is merged into the bank's through `fgbudget-merge`, recorded, and can
  be split apart) and `keep_both` (remembered: the pair is never asked about again). An
  answer that does not fit the item is `Mismatch`; an item already answered is `NotFound`, so an answer
  sent twice does nothing the second time. A `categorize` item whose transaction was filed
  in a client meanwhile is closed and `NotFound`: no answer replaces that choice.
- `accept(file, ids)`: takes each sure suggestion, skips the rest.
- `resolve_many(file, ids, BulkAnswer)`: one answer for many items (`accept`, `categorize`,
  `keep_both`, `dismiss`), every budget change of the call in one write, the rules `always`
  makes or moves included and reported. An item the answer does not fit is skipped with a
  reason; one payee given two categories refuses the call. A dismissed `categorize` item stays answered as
  `dismissed`: maintenance does not open it again and retention keeps it.
- `close_filed(file, transactions)`: closes the `categorize` items of transactions an
  edit just filed or deleted, single or bulk, in the same request.
- `suggest(file, questions, may_store)`: asks the model about transactions a person named,
  saved or still a draft, and answers a `Proposal` each; nothing is applied and the budget is
  not written. With `may_store` a proposal is kept on the transaction's open `categorize`
  item. One request per file at a time, `suggest_per_minute` questions a minute.
- `maintain(file)`: closes items that no longer apply and opens a `categorize` item for each
  transaction still uncategorized after the rules ran.
- `open_duplicates`, `open_receipt`: findings from bank sync and received mail. A pair a
  person called different (`keep_both`, or a split-apart) opens no item. A pair with
  `is_transfer` is a `duplicate` item that proposes a transfer: `merge` links the two rows
  (`fgbudget-merge::link_transfer`), and it closes once either row is a transfer or split.
- `prune_merges`: retention for merge records whose two transactions are both gone.

## Suggestions

A suggestion comes from the budget's own history first: when at least `history_min` of the
payee's last `history_window` categorized transactions exist and `history_share` percent of
them agree, that category is suggested with the share as its confidence. Otherwise the
categorizer is asked, with recent payee and category pairs of the budget as examples. One run's
questions go together (`categorize_batch`), so they share requests when the categorizer batches. A
confidence of `sure_confidence` or more is "high". Nothing is applied without a person
unless `auto_apply` is on and the confidence reaches `auto_confidence`.

The model never decides money. It is offered the budget's own live, visible category ids,
its answer is checked against that list and the budget again, and amounts, payees and dates
never come from it. Money leaving an account is never filed under an income category on a
model's word. A suggestion whose category was hidden or deleted since is neither shown,
taken by `accept` nor applied without asking. A model that cannot be reached leaves the item open without a suggestion
and is asked again at the next run. A reply that is not the requested JSON is asked for again
`reply_retries` times (default 2), and one cut at the token limit by the categorizer with more
room; after that the item opens without a suggestion and unsettled, and the next run asks
again. Three transactions in a row without a usable answer end the asking for that run
(`Maintained::skipped` counts the rest). The labels of a receipt's lines are asked for under
the same bounds.

A finding is unique per file, kind and transaction pair, answered ones included, so it is
never asked twice. One exception: a transaction that is left without a category again
(cleared in a client, or its category deleted) has its `categorize` item opened again.

`rescan(file, ids)` asks again about open categorization items using current reference
passages. It replaces their suggestions, never their categories, and skips resolved items,
other kinds, and transactions or suggestions changed during the request. A model failure
keeps the previous suggestion; a usable "none fits" answer clears it. Rescans share the
on-request suggestion limits.
