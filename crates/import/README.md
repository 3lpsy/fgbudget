# fgbudget-import

Actual Budget's import reconciliation, as a plan. Incoming transactions are normalized, run
through the rules, paired with the transactions the account already has, and turned into a list
of inserts and updates. Nothing is written here: no database, no clock, no async.

`docs/internal/PROTOCOL.md` section 13 is the specification; section 16 lists what differs.

## Use

```rust
let batch = normalize_file(&rows, account_id, PayeeNames::TitleCase, &mut world)?;
// or: normalize_bank(&bank_rows, account_id, &BankOptions::default(), &live_categories, &mut world)?
let plan = reconcile(batch, &existing, &rules, &mut world, &Options::default())?;
```

- `existing` is the account as `v_transactions` shows it, in that view's order, plus the
  account's deleted rows (flagged `tombstone`) when `reimport_deleted` is false.
- `plan.entries` has one `Decision` per row: `Add`, `Update`, `Unchanged`, `Locked` or `Dropped`.
- The caller inserts `plan.new_payees` and `world.created_payees`, then applies the entries.
  An added transaction without a `sort_order` gets `now_ms - sort_index * 1024`.
- Ids for new transactions and payees come from the generator the `World` was built with.

## Manual match

`Options::manual_match` is fgbudget's own fourth pass, off by default. It pairs a bank row with a
transaction entered by hand whose amount is close but not equal (a tip, a pending amount) and
writes the bank's amount. With its default tolerance of zero it finds nothing upstream's passes
did not, so the result equals upstream's.

`Options::settle_pending`, also fgbudget's own and off by default: a transaction that is
still uncleared takes the amount of the booked row carrying its imported id, so a hold
that posts with a tip ends at the bank's amount. Upstream never writes an amount.

`Options::held_match`, fgbudget's own last pass and off by default: a booked row no other
pass matched settles a hold (`Existing::held`) that this batch did not report, so the bank no
longer lists it as pending. The hold must be of the same amount, or alike in the bank's text
and within the tolerance, and within the days. It takes the booking's id, amount and raw data
and keeps its own payee, category and notes.

## Layout

- `normalize/`: file and bank-sync rows into `Prepared` rows; payee lookup; upstream's title case.
- `matching/`: the imported id lookup, the fuzzy dataset in V8's sort order, the passes.
- `plan/`: the update of a match, the insert of a new row and its splits, `reconcile`.

## Tests

`tests/vectors/import.json`: `machine` was produced by upstream's released client, `ported` is
upstream's own test cases as data, `derived` was written by hand. The generator is in
`tests/compat/rules-import/`.
