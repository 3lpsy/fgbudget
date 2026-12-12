# fgbudget-webui-view-accounts

`/accounts`: every open account, on budget first, with its balance and the state of its
bank link, then the bank connections.

- Above the list: "Net cash" (every open account but investments, debts counting against;
  its tooltip says so), and the actions in one row.
- Each row: the name (leads to the account's transactions), the balance, and one status line
  that starts with the bank that feeds it, or "Not linked";
  short enough for a phone ("Not linked, updated today", "Synced 8 min ago, 2 pending"); a longer
  one wraps, never cuts. A link that expired turns the row's action into "Reconnect". Where
  the bank's own balance disagrees with the cleared one, "bank says X" follows in the warning
  colour (`status_parts`).
- Banks (`banks.rs`, `groups.rs`): a connection is the link to the bridge, not a bank, so it
  reads "SimpleFIN connection" with its sync state and "Manage", and under it one line per
  institution ("Harbor Credit Union: 3 accounts") over the accounts fed there, each with its
  link state and the bank's balance once a sync read it. A connection also says how many of
  today's requests to the bridge are left ("16 of 20 bank requests left today"), in the
  warning colour with when the next comes back once three or fewer are (`requests.rs`).
- "Sync now" (`sync.rs`, `sync_note.rs`) is busy from the press until no bank is syncing, and
  the line under it follows the banks: "Syncing…", then how it ended ("Synced just now", or
  the bank that needs someone), or calmly when the banks can be asked again (`wait.rs`).
  Before a press it warns when a bank has three requests or fewer left today. No answer
  moves the rows: the line keeps one line on a wide screen, and on a narrow one two from
  the first press or warning until the page is left, none on a quiet page. The shell, not
  this page, reloads everything while a sync runs, so every page sees what it brings.
- "Connect" takes a SimpleFIN setup token (`token.rs`, also the reconnect sheet) and
  leads to the bank's accounts (`links.rs`): each feeds a budget account, a new one made from
  it, or nothing, from an optional first day. "Link" is that sheet's one action. A connection
  that used its day of requests shows an expected wait with a single "Done" (`link_states.rs`).
  The offered accounts stand under their institution. A bank that keeps silent is not waited
  on: after 5 s the sheet says it is still asking, after 20 s it stops and offers "Try again"
  (`link_load.rs`, `wait.rs`).
- The menu beside "Connect" holds "Sync range" and "Export range" (`range.rs`), offered once
  a connection feeds an open account. Both ask for a span of days in the log's range sheet
  (`RangeSheet` of the component kit, with `date` fields), the connection when there are
  several, which of its accounts, and for an export whether to ask for pending rows. The
  sheet stays open with the answer (`range_result.rs`, words in `range_words.rs`): per account
  what the bank returned, and for a sync what was added, updated, unchanged and skipped, with
  why. An export ends in "Download CSV", a link to the file the server answered.
- A destructive action never sits beside the primary one: "Disconnect this bank…" and "Close
  this account…" are quiet lines under the footer (`apart.rs`) that lead to a question saying
  what happens.
- Every sheet's write is the shared `use_write()`: its button stays busy and its sheet open
  until the server answers; done, everything reloads and the sheet closes; refused, what was
  typed stays and a sentence says what to do (`refusal.rs`, with the 409 wording passed to
  `on_conflict`). A write runs to its end even if its sheet is closed.
- A server without bank sync shows one quiet line that says what the feature is and where
  it is switched on. A budget with no account says what an account is for.
- Connect, its menu, Manage and Reconnect are offered only when the session says the open budget's
  banks are this person's to manage (`access.rs`). A member it was shared with keeps "Sync
  now" and reads who manages the banks, by name.

`status.rs` holds the rows' lines and `plan.rs` what a press of "Link" does; the tests cover
the words, the sync line's states and the gate.
