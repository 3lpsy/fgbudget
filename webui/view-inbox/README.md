# fgbudget-webui-view-inbox

`/inbox` combines categorization, receipts, duplicates and pending proposals.

- Types is a checkbox dropdown. All selects every available type; individual types can be
  combined. `/inbox?show=proposals` starts with only proposals selected.
- Sort by Date, Amount, Name or Type, with a direction toggle beside it. Date uses transaction
  date or proposal creation time. Amount uses signed transaction amounts; proposals with
  multiple rows or no amount stay last in either direction. Name uses payee or proposal summary.
- The complete inbox and the newest 500 waiting proposals (`proposal_window`, one server page)
  are read before filtering and sorting. Display starts at 50 cards and grows by 50; the type
  counts and the count line include the proposals behind that window.
- Changing filters or ordering resets the display limit and clears selections.
- Inbox selections and proposal selections keep separate action bars when shown together.
  Inbox actions file suggestions, categorize, keep duplicates apart or dismiss items.
  Proposal actions approve or reject changes. Every budget change first asks for confirmation.
- `Desk` keeps changed previews and failed proposals visible until reviewed or dismissed.
  A failed card does not inflate the pending count. Successful changes offer Undo.
- Empty states distinguish an empty inbox, disabled inbox and filters matching no cards.

`feed.rs` owns collection, filtering and stable ordering. `controls.rs` owns the dropdown and
sort controls. `page.rs` composes the cards and the existing confirmation workflows.
