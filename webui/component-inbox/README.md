# fgbudget-webui-component-inbox

One inbox item as a card with its answers: `InboxCard { item, categories, is_compact }`. The
inbox page shows the full card; the budget's desktop rail shows the compact one.

- Categorize: the suggestion with why; Accept, Change (pick another) or Always, which also
  makes a rule for the payee. Without a suggestion (no model, or it had none) it is the
  transaction and a category picker, nothing else.
- Receipt: the lines with a category each to confirm or change, shipping and tax spread across
  them, and whether the total matches the charge; Split, Keep as one or Not a match.
- Duplicate: `MergePair` of `component-transactions` shows the bank's transaction and the entered
  one as the merge sheet does, with Merge (undone from its toast) and Not a duplicate.

`receipt_splits` turns a receipt into split parts that always sum to the charge exactly.
Every answer goes through `answer.rs`, which hands the counts the server answered to the
navigation's badge.

A suggestion's card offers Accept, Accept always and Change. Accept always first reads the
rules (`clash`): with none for the payee it says the rule it makes and how many other
waiting items it files now; when a lone "payee is" rule already files it so it only files;
when one files it elsewhere it offers to update that rule rather than add another.
A rule only another app can edit may leave conditions out of its list, so it never proves the
payee filed; one that files it elsewhere still keeps Accept always from adding a rule beside
it, and the card says only that app can change it and files without a rule.
Pressed, Accept always is one `POST /inbox/bulk`: the server files the items and makes or
moves the payee's rule in one write, as the card said it would, and answers what it did to the
rules. `filed_toast` is the toast with Undo: it writes the old categories of the filed items
back in one bulk call, gives each rule the server moved its old category and deletes the ones
it made.

`ProposalCard { proposal, has_moved, is_busy, selection }` is one proposal: who or what
proposed it, its note as plain text, the summary and `ProposalRows`, then Approve and Reject.
The rows are grouped on a phone (label, day and account, then field: before to after) and a
table of what, field, before and after from 900px; a skipped row is set back and says why
in words (`skip_words`), and rows the stored preview does not keep read "and N more".

An uncategorized credit payment can be recorded against an account or linked to a matching row. Categorize instead keeps refunds on the regular category form. Any writable categorize card can also be marked as a transfer.
