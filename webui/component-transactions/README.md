# fgbudget-webui-component-transactions

Transactions as the pages show them, and the one sheet that adds and edits them.

- `TransactionList` groups a newest-first list under a heading per day with the day's sum;
  `TransactionRow` is one row. A press opens the transaction in the sheet.
- `EditorProvider` holds the sheet above the pages; `use_editor().add(account)` and
  `.edit(transaction)` open it from anywhere.
- The sheet: Expense, Income or Transfer; the amount on the number pad (or the keyboard);
  payee with suggestions, category with what is left in it, account, date, notes, cleared;
  Split turns the category into parts that must add up exactly; an edit can delete.
- `draft.rs` is the form as plain data. `Draft::to_input` is the only place a form becomes a
  `TransactionInput`, and it is what the tests cover.
- Merging (`merge/`): the sheet's "Merge with…" opens ranked candidates, each with payee, day,
  account, amount, a Bank, Phone or Manual badge and how far off it is when not exact; one
  press merges and the shared toast offers Undo (a split-apart). An edited form is saved
  first. A merged row says "Merged" and its sheet has "Split apart" with what comes back,
  disabled while `merged.can_split` is false. `MergePair` is the inbox's possible duplicate:
  the same two rows with Merge and Not a duplicate.
- Linking: a candidate in another account with money the other way (`link: transfer`) stands
  under "These may be one transfer"; a press links the two as the halves of one transfer
  (`linked_toast`, Undo splits them apart). Such a row's sheet says "Linked as a transfer".
- Selecting (`select/`): `SelectBar` and `Selection` select rows: Select (`SelectToggle`,
  which a page puts at the right of its toolbar), a hold on a phone,
  Ctrl or Cmd with a press, Shift for a run. The bar sets category, payee or cleared, deletes
  (asked first), merges exactly two or links them when they are money out of one account and
  into another, each as one write whose toast undoes it, offers a rule when the rows share a
  payee, and says a refusal in the server's words.
- `Period` (`period.rs`): the month, the twelve months that end with it or all time, for a
  page that lists one category's or one group's transactions; `total_line` words their sum.
- Suggesting (`suggest/`), only where `about.features.categorizer` is on (`use_can_suggest`):
  the sparkle beside the category field (`#tx-suggest`, Alt+S anywhere in the form) asks the
  model about the saved transaction, or about the form once payee or amount changed. Nothing
  is written. The answer fills an empty category and is said in the line under the field
  (`#tx-suggested`); a category the person chose stays, with "Use suggestion"
  (`#tx-use-suggestion`); a failure is the server's sentence in that line. Alt+S goes by the
  key's place, so it works where Alt types a letter, and needs the focus inside the form.
  The bar's Suggest (`SuggestMany`, 1 to 20 rows) opens `SuggestReview`: a tick per row, then
  one bulk write per distinct category, since a bulk write sets one, and one toast undoes all.

A credit register offers Record payment with the receiving account filled in. Mark as transfer on an existing transaction shares the Inbox’s account and bank-row chooser. View other side opens the linked entry in its register.
