# fgbudget-bank-sync

Bank sync through SimpleFIN, composed from `fgbudget-simplefin` (the protocol),
`fgbudget-import` (upstream's reconciliation), `fgbudget-rules` and `fgbudget-changes`. It has
no HTTP routes: `BankSync` is the service the worker calls, and handlers call it as
`BankSyncHandle`, the `fgbudget-bank-sync-api` `BankService`. Authorization is the caller's.
The types handlers see live in `fgbudget-bank-sync-api` and are re-exported here.

- `connect(file, setup_token)` claims the token and stores the access URL sealed, in one
  step that ends even when its caller is dropped; the same token sent again answers with
  the connection it made (`bank_token_claims`, by the token's hash). `reconnect` replaces
  the URL the same way; `disconnect` forgets it. `connections(file)` lists them.
- `provider_accounts`, `link_account`, `unlink_account`: which account at the bank feeds
  which budget account, from which day. A list read in the last five minutes is answered from
  memory, so opening the linking screen twice is one request.
- `seed_connection(file, setup_token)`, `seed_links(file, pairs)`: what a deployment seeds
  from its settings. A file with a connection keeps it, a token is sent to the bridge once
  (its SHA-256 is kept in `bank_setup_attempts`), and a pair links only when the bank account
  and the open budget account each exist exactly once.
- `sync_connection(id, now)`: asks for everything since the last sync minus `overlap_days`
  (30 days while a linked account is off from its bank's balance, `sync/behind.rs`, or its
  data at the bridge is more than `stale_days` old, `sync/fresh.rs`; the overlap counts from
  the bridge's balance date when that is older than the last sync), maps
  it, runs `import::reconcile` (rules included, plus the manual-match pass) per linked account
  under the file's lease, and writes the plan with `fgbudget-writes::apply_changes`.
  Returns a `SyncSummary`: added ids, counts, notices and `near_misses` for the inbox.

A connection is the bridge link, not a bank: its accounts may belong to several institutions.
Each link keeps its own (`bank_account_links.institution_name`, `institution_domain`), read
from SimpleFIN's per-account `org` when the account is linked from a fresh list and again at
every sync, which also fills links made before it was kept. `ConnectionView::institutions`
counts the linked accounts per institution, and the connection's name is the list of their
names, `"SimpleFIN connection"` while none is known.

A bank or bridge failure is never an error of the call: it becomes the connection's status
(`needs_reconnect` when the bridge refuses the access URL or reports an auth notice, `failed`
otherwise) and the summary's state.

## The request budget

SimpleFIN allows about 24 requests a day per access URL. Every request that carries one goes
through `BankSync::ask` (`requests/ask.rs`): both kinds of sync, the linking screen's account
list and link seeding. Before anything is sent, each request the read will make (a sync sends
one per window of its range) is recorded in `bank_requests`, all or none, and the rows of the
last 24 hours are the count: a true rolling day that survives a restart. A window the bridge
then fails stays counted, and a connection keeps its count through `reconnect`.

Past `Settings::max_daily_requests` (20) nothing is sent and the call answers
`BankSyncError::RequestLimit { retry_at }`, leaving the connection's status alone. `sync_wait`
asks the same without recording, and `request_usage` reads the count. Seeding may use only
half of the day; over it, `seed_links` says so in `SeededLinks::limited_until`. Claiming a
setup token is a request to the bridge and is counted too: `connect` starts the new
connection's day with one, and `reconnect` counts before it sends, so a connection past its
day keeps its one-time token unspent.

The linking screen's list (`provider_accounts`) gives the bridge `Settings::accounts_timeout`
(15 seconds) and answers `Unreachable` past it: a person waits on it, where a sync has the
client's whole request timeout.

## The starting balance

Imported transactions only cover the link's window, so their sum is not the account's
balance. Once per link and budget account (`bank_account_links.starting_balance_at`), after
the import of a sync that reports a balance, `sync/starting.rs` adds upstream's "Starting
Balance" transaction: cleared, flagged, in the income category "Starting Balances" on budget
and without one off budget, for the bank's balance minus what the account has cleared, dated
the day before the oldest imported transaction or the link's start. A link that synced before
this existed gets it at its next sync, a link moved to another account gets it there, and an
account that already has a starting balance (flagged, or paid to that payee) gets none: the
gap is a notice and the summary's `starting_balances`. Later the link's `last_balance` beside
the cleared balance shows any difference; nothing is adjusted again.

The bank's `balance` is taken as its posted balance, signed as reported (a card that owes is
negative). Pending rows are imported uncleared and are in neither side. `available-balance`
is not used. Both are unverified against a live bridge; a wrong assumption shows as a
difference. Upstream differs: it dates the transaction on the oldest transaction's day and
subtracts every downloaded row, where this subtracts what the account holds cleared.

A starting balance is never matched to a bank row.

## Schedule links

New imports preserve the schedule assigned by a rule. A charge outside its expected amount
band can still link when exactly one live, incomplete recurring schedule matches its payee,
account, date and other rule conditions, with the same amount sign. Ambiguous matches stay
unlinked. The stored rule retains its amount condition for clients and forecasts.

## Reading a range again

`BankSync::sync_range` asks one connection for a span of days a person names and imports it
through `import_rows`, the path a sync uses, for all or some of the connection's linked
accounts. It records nothing a scheduled sync reads: the connection's status and last sync,
each link's balance and its starting balance stay as they were. `BankSync::export_range`
asks the same and answers the bridge's rows as CSV (`range/csv.rs`), with pending rows when
asked for that read, and writes nothing. Both go through `ask`, so every request is counted
and a range past the day's limit is `RequestLimit` before anything is sent; a span longer
than `max_range_days()` (the client's range times its windows) is `RangeTooLong`.

An `AccountResult` says why rows were left out (`Skips` by `SkipReason`): not posted while
pending is off, dated before the link's start, matched to a deleted or a reconciled
transaction, dropped by a rule, unusable, or refused by the budget or by a merge. `Returned`
is what the bridge answered per link before any of that.

## Policies

- Pending: `Settings::include_pending` (on) imports pending rows as uncleared. One that posts
  under its id takes the posted amount. One the bank books under another id settles in place
  (`import`'s held pass: the same amount, or alike text within `duplicate_percent`); a booking
  too unlike for that is added, and reported with the hold as a near miss when close. A hold
  the bank drops is deleted by `sync/holds.rs` once it is 7 days old and a clean answer that
  asked for its day leaves it out; its raw data is marked, and the id reported again, or a
  late booking the held pass settles it with, revives the row.
- A transaction deleted in the budget stays deleted (`reimport_deleted` is off) and is not
  written to again.
- A link whose budget account is closed or deleted is left out of the sync, as upstream
  skips it; a reopened account catches up from its last sync. Linking again to another
  budget account, or from an earlier day, reads the link from its start.
- `near_misses` pairs a bank transaction with a hand-entered one for a person to judge: an
  added row close to one no pass matched, an earlier import entered again by hand within
  `duplicate_percent` of its amount and `duplicate_days`, and an added row of the very amount
  of a row another source imported under an id of its own (an id and no synced data: a
  bank's file imported in an Actual client), which strict id checking keeps from every
  matching pass. Nothing close but unmatched is merged without an answer.
- The first match of a bank row to a transaction no bank reported is a merge made through
  `fgbudget-merge`: recorded, with the bank's amount and date on the kept transaction (upstream
  keeps the entered date), and it can be split apart. After a split-apart the bank's row is
  a transaction of its own, matched by its id from then on, so the pair is not merged again.
- A deleted row that a merge absorbed is ignored when a live row carries its bank id.
- A payment between two accounts that both banks report: an added row with exactly the
  opposite amount in another account within `transfer_days` is linked with it as one
  transfer (`fgbudget-merge::link_transfer`, undoable) when both are posted bank rows of
  bank-linked accounts, nothing else fits on either side, and either bank's payee or text
  reads like a payment or a transfer (`is_transfer_text`); otherwise the pair is a
  `near_misses` entry with `is_transfer`, and a log line says which condition failed. The
  institutions and the days between the two do not matter inside the window. A pair split
  apart is never paired again.
- A payee a bridge words "Transfer to X" or "Transfer from X" is kept so only when X is one
  of the budget's accounts or a bank account that feeds one (`sync/outside.rs`). Anybody else
  becomes the plain payee X, to categorize as a purchase or as income; what the bank called
  it stays the row's imported payee.
- A rule that names a transfer payee makes the added row a transfer with a written other
  half. The other account's bank row is matched to that half when it comes later, and
  absorbs it (a merge) when it was imported first.
- A rule's split that does not add up is imported unsplit.
- The access URL is sealed with XChaCha20-Poly1305 (`SealKey`, 32 bytes from a hex key file),
  a random nonce per value and the connection id as associated data, stored as
  `v1:<base64>`. It is opened only to make a request and is never logged or returned.


Recurring items can opt into Any date. For a booked SimpleFIN charge, a unique matching schedule can link on payee, signed amount and its remaining conditions even far from the expected day. The same check runs when an unlinked bank authorization first settles under its original ID. A native rule match wins. Resyncing a booked, reconciled or deleted transaction preserves its linkage. A pause or cancellation turns off the fallback. The Actual schedule still supplies its original dates to forecast and upstream clients.
