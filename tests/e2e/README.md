# Browser journeys

Journeys drive headless Chrome through `chromedriver` and `thirtyfour` against the real
`fgbudget-server serve`: an empty data directory and one loopback port. The server serves the
web UI built with the `fixture` feature in place of the bundle it embeds, so every page load
starts from the same invented household (November 2026, $420 to budget, seven inbox items,
seven proposals).

- `journeys/journeys.rs`, at 390px and at 1440px: open the month and change what Groceries is
  given, add a transaction on the number pad, accept an inbox suggestion, make a read-only API
  key (its secret shown once) and revoke it, then load every other page. Each page must fit
  the width: no sideways scroll, no control outside the viewport and no group name cut short
  (`src/fit.rs`). The report's Monthly totals keeps every row to one line and one height,
  measured again at 320px on the phone run.
- `journeys/changes.rs`, at both widths: a split transaction, a hold for next month and its
  reset, deleting a category into another, renaming, closing and reopening an account, merging
  payees, switching to and creating a budget, a read-only sign-in, and a first budget.
- `journeys/bridge.rs`, at both widths: a refused and an accepted bank setup token, linking the
  bank's accounts, a sync pressed from the keyboard (its busy button keeps the focus) to how
  it ended and its cooldown, unlinking, disconnecting after its question, reconnecting, a
  sync asked on Accounts and seen arrive on the Inbox, the bank's daily request ceiling (a
  setup token with `busy` in it), a member's view (`?as=member`), a first budget's empty
  accounts page, then the accounts, inbox and settings pages on a server with every optional
  feature off (`?as=basic`).
- `journeys/observe.rs`, at both widths: the notifications feed (unread markers, repeated
  failures folded into one, details, the next step's link, mark all read, dismiss), the
  admin's log read on by scrolling, turned oldest first, narrowed by level, by text, by a range
  of time and by pressing a record's request id, and the
  server section of Settings.
- `journeys/settings_edit.rs`, at both widths: the pencil opens one section of server settings
  and holds the others, a number out of range is caught under its field, a row the environment
  decides stays text under "Show all", one Save answers with one toast and leaves the row
  waiting for a restart, Cancel forgets what was typed, a section of locked rows has no
  pencil, and a member (`?as=member`) is offered none of it.
- `journeys/polish.rs`, at both widths: a rename the server refuses keeps its sheet and the text,
  Tab stays inside a sheet and Escape hands focus back, a message touches no row, and a
  household of 5,000 transactions and 200 categories (`?as=large`) pages and fits. Repeated
  Enter presses on Show more load successive batches and keep focus on the same button.
- `journeys/merge.rs`, at both widths: a candidate entered on a phone, an edit saved before
  merging, a duplicate merged from the sheet's ranked candidates, the row marked, split apart,
  two picked rows merged and undone from the toast, the inbox's possible duplicate merged and
  undone, a transfer offered the bank's record of its other side and merged there, and a category picked by typing in the searchable picker.
- `journeys/proposals.rs`, at both widths: the Proposals chip and its count beside the
  navigation's badge, a proposal's rows and skipped rows, approve and Undo, reject, a preview
  the budget moved under shown again before it is approved, one that fails and says why, two
  approved at once through the confirmation sheet, and the empty list.
- `live_bulk`: on the real backend with a loopback bank: Accept changes asks first and files
  four of seven inbox items, one is selected and dismissed, Accept always files a payee's two
  with a rule and is undone; then 55 ledger rows are categorized by "All matching" and undone.
- `live_link.rs`: two rows in two accounts linked as one transfer from the candidates and
  from the selection bar, undone and split apart.
- `live_suggest`: the sparkle fills an empty category, offers "Use suggestion" over a chosen
  one, says the server's sentence when the model is down, and reviews several at once.
- `journeys/live_merge.rs`, at both widths, on the real backend: merge from the candidates and
  undo, merge two picked rows (a hold on a phone, Ctrl and a press on a desktop) and split
  apart from the sheet, a pair the server refuses, and no likely matches.
- `journeys/live_category_group.rs`, at both widths, on the real backend: a group another client
  made, opened by its address: the month's figures, its two categories, its three transactions
  and their total, a rename through Edit group, one step up, and a category opened from its table.
- `journeys/locale.rs`, at both widths: a budget whose Actual client set its own format
  (`?as=abroad`, `dot-comma` and `dd.MM.yyyy`): its figures, the days of the list, the number
  pad's comma, a transaction entered as `12,5` and the report's axis read that way.
- `journeys/rules.rs`, at both widths, on 126 rules (`?as=large`): the list shows its first 50
  and grows as its end is reached, and with its end held in sight (rows hidden) it asks again
  on every landed step until all 126 are listed; the search finds rules by either sentence,
  keeps the keyboard, says when nothing matches and clears.
- `journeys/recurring.rs`, at both widths: Recurring reached through the sidebar or More, the
  summary's flagged count and the missed bill leading what falls due, search and the status
  filter, an Edit on a suggestion prefilling the add sheet, two suggestions confirmed through
  the sheet and undone from the toast and one dismissed, an add the sheet refuses and then
  takes, a range edited, a pause and a resume from the "..." menu, a delete after its
  question, December's Subscriptions sheet showing the bill due and "Budget it" filling it, a
  transaction made recurring from its sheet and its row marked, the off note and no navigation
  entry on `?as=basic`, and on `?as=large` a month of dates showing six until "Show all" and
  67 items paging from their first 50.
- `journeys/mail.rs`, at both widths: Received mail reached through the sidebar or More, the
  summary and the six messages that wait, All and a search, two messages ignored from the
  selection bar and the ignore undone from the toast, one deleted after the sheet asks, a
  receipt pasted, matched and opened from its toast, a dinner with two candidates settled by
  Assign, an unmatched order given an account with the pencil and kept in review, an explicit
  Make transaction followed by undo, another creation and undo, set aside from the "..." menu
  and restored, run again from its button, a rule made from it and tested on it, the rules
  moved up from a menu, renamed and deleted after the row asks, the Bramble Books transaction
  marked "From mail" with its details saved and its message one press away, the off notes and
  no navigation entry on `?as=basic`, and on `?as=large` messages paging from their first 50
  and all 63 rules listed.
- `journeys/reference.rs`, at both widths: Reference Data reached through the sidebar or More, the
  summary, the state filter and a search, the order list's figures and text, a job with one
  rule tying two lines, deciding one by the rule and one by the model and proposing both, the
  one-off document done after it, a note pasted with a last day and opened from its toast, kept
  for good with the pencil, a text file read in the browser and titled by its name, a delete
  after the sheet asks, the off note and no navigation entry on `?as=basic`, and on
  `?as=large` 75 documents paging from their first 50.
- `journeys/recovery.rs`: a failed JavaScript import clears the boot screen, and repeated Settings
  load failures recover on retry without accumulating document listeners on focus.
- `journeys/live_assistant.rs`: the real browser reads two consecutive, separately paced responses
  from a loopback model. Both partial replies finish in the open drawer, restore Send and match
  the stored conversation.
- `journeys/assistant.rs`, at both widths, on the fixture's scripted turns: the Assistant
  reached through the sidebar or More, the earlier conversation opened with its tool calls on
  one closed line and then each, deleted after the row asks, a question answered from the
  accounts, a change proposed and followed to the inbox's Proposals, a read-only sign-in
  (`?as=reader`) that proposes nothing, and the off note with no navigation entry on
  `?as=basic`.
- `journeys/credit_payment.rs` covers absent and ambiguous withdrawal matches, Inbox resolution, peer navigation and undo on desktop and phone.
- `journeys/budget_rows.rs`, at a phone's, a tablet's and a desktop's width: Savings goal and Add
  group share one row above the column names, and in a group's row on Budget and on Categories
  the chevron, the name and its marks share one vertical centre with the totals, or on a phone
  sit above them when a word would not fit beside them. A long name takes two lines of whole
  words at most and keeps its title. A 10-character figure widens the columns and the table
  stays in sight.
- `journeys/sign_in.rs`: sign out, see only the gate saying so, sign back in.
- `journeys/live_session.rs`, on the real backend: the session cookie. A token in the address
  signs the browser in, a category another client made opens in a second tab
  (`App::new_tab`, which the console watch and the loopback guard do not follow), signing out
  in one tab signs out the other, and a link opened signed out lands on its page after a
  `#token=` and after the sign-in callback, with no token left in the address or in storage.
- `journeys/live_rum.rs`, on the real backend with `[ui.rum]` on, behind a TLS front
  (`src/tls.rs`) as monitoring needs a secure context: `/rum-config` refuses an anonymous
  caller, the SDK served is the pinned release, and a signed-in page's click, failed call,
  view and uncaught error reach a `/rum/` relay stub naming the account, with their ordinary
  query values and without a credential.
- `journeys/live/`, at both widths, on the real backend: the candidate as a development server
  with the UI it embeds, signed in through `#token=` with a `dev-key --session`. One household
  from the first budget to signing out: accounts, groups and categories, budgeted amounts,
  transactions (a split, a transfer, an edit, a new category, a delete), money moved, an
  overspent category covered, a hold, the months either side, an account closed and reopened,
  payees merged, a rule, the report, the features-off states, a change from another client,
  and an API key made and revoked. After every write `sync.rs` polls until the screen shows
  what a fresh `GET` answers, so a figure that is kept instead of refetched fails the journey.
- `journeys/live_bridge/`, at both widths: connect a bank, link its account, sync, see the
  imported transaction, answer its inbox item and disconnect the bank. The candidate refuses a bank bridge on plain
  HTTP, so this journey serves the same router and the real bundle from its own process, with
  the loopback bank and model of `crates/bridge-fixtures`.

- `journeys/upstream_client.rs`, no browser: upstream's own client check, every step of
  `journeys/compat/client`, against the candidate with recurring items on. It fails when a step
  disagrees or skips itself, or when the client is not the release `/info` names.

Every journey also fails when a page logs a console error, throws, violates the server's
Content-Security-Policy or requests anything beyond loopback (`src/browser/console.rs`,
`guard.rs`).

Run them with `just cargo-e2e`. `FGBUDGET_E2E_OUTPUT=<dir>` saves a screenshot per step;
`FGBUDGET_E2E_UI_DIR=<dir>` serves another fixture bundle than `dist-fixture/`, and
`FGBUDGET_E2E_LIVE_UI_DIR=<dir>` another real bundle than the embedded one.
`FGBUDGET_E2E_COMPAT_WORK=<dir>` gives upstream's client check (`journeys/compat/client`, Node and
its locked npm install) a work directory: `journeys/upstream_client.rs` runs it there, and the
real-backend journey also runs it on the budget the browser made. The server and
chromedriver each bind a port of the kernel's choosing and say which, and no child is forked
while a server copy is being written (`src/spawning.rs`): two journeys run at once. In CI the
browser gate projects the fixture bundle at `dist/fixture/` and the real one at `dist/app/`,
passes the server as `FORGE_CI_INPUT_SERVER_PATH` and the packed client as
`FORGE_CI_INPUT_CLIENT_PATH`, and sets `FORGE_CI_BROWSER_REQUIRED=1`, which turns a missing
browser or input into a failure.
