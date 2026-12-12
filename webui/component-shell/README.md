# fgbudget-webui-component-shell

The frame around every signed-in page, `Shell { place, title, onadd }`.

- One component tree for every width. Under 900px the stylesheet shows the bottom tab bar
  (Budget, Transactions, Inbox with its count, Accounts, More) with the round add button in
  its middle, where it covers nothing; from 900px it shows the sidebar with the open budget,
  every place and the open accounts with their balances. Recurring, Received Mail and
  Reference Data are listed only while the server's `about` says they are on, asked once per
  session.
- The inbox's badge counts the items that wait plus the proposals that wait, on a server
  that has proposals switched on; it asks nothing about them otherwise.
- A sign-in that may only read gets a "Read only" tag in the top line and no add button.
- The top line carries the page title, or the month switcher on the budget.
- The sync indicator sums the bank links up in one line and leads to Accounts; the avatars
  are the people who share the budget.
- The toast region lives here, so a confirmation or failure is announced wherever it came from.
- While an account reads as syncing, and for a few looks after a page calls
  `Api::sync_asked()`, the shell reloads everything every two seconds (`watch.rs`), so a
  bank sync shows on whatever page is open. It asks nothing otherwise.
