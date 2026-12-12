# fgbudget-actual-queries

Read-only queries over one budget database, in Actual's own schema (`fgbudget-actual-orm`): what
fgbudget's UI, API and worker show, computed the way an Actual client computes it. Every
function takes a `sea_orm::ConnectionTrait`, usually `sync_core::Budget::db()`. It never writes;
changes go through `fgbudget-changes` and sync-core. Entities first; raw SQL only for views,
grouped sums and joins the ORM cannot say, every value bound.

- `accounts`, `account_balances`: live accounts in the client's order (`sort_order`, name), each
  with cleared and uncleared balances (a split counted once, through its parent).
- `category_groups`: live groups (`is_income`, `sort_order`, `id`) with their live categories
  (`sort_order`, `id`), hidden ones flagged.
- `account_activity`: per account, how many live transactions are not cleared and the date of
  the newest one.
- `payee_last_used`: the newest live transaction date per payee, through `payee_mapping`.
- `series_names`: the live payee and account names for a page of recurring suggestions, in
  request order, including repeated pairs.
- `payees`: live payees in the client's order, a transfer payee named by its account, with the
  number of live transactions that resolve to each through `payee_mapping`.
- `payee_page`, `rule_page`: one keyset page (folded name then id; id), one row past it.
  Payee and transaction search compare `fgb_fold` of each text with the folded search
  (`fgbudget-text-fold`), so case and accents are aside as in an Actual client. `payee_usage`: count and newest date of the listed payees, one grouped statement.
  `transactions_by_ids`: the listed transactions with their parts, in two statements.
- `transactions(filter, page)`: top-level transactions in the client's order (date descending,
  starting balance last in its day, `sort_order` descending, id), each split with its parts,
  transfers with their other half and account. `TransactionFilter`: account, date range,
  category, category group (any live category of a live group), payee, text (with
  `search_amount`, an amount too), cleared, reconciled, uncategorized, amount range. Pages of at most
  `MAX_PAGE` with a keyset `Cursor` (text form for clients). `transaction(id)` reads one.
- `uncategorized_count`: what the client's uncategorized page counts.
- `transaction_summary(filter)`: how many transactions a filter lists and what their rows add
  up to, a split adding only the parts in the filter's category, group or payee. `category_usage(month)`:
  per category, how many the list shows in all and in a month. `category_top_payees`: the
  payees a category's rows went to, largest sum first.
- `by_imported_id`, `match_candidates`: the two lookups import matching makes
  (`docs/internal/PROTOCOL.md` section 13).
- `payee_category_history`, `categorized_examples`: what a payee was filed under before, and
  recent payee and category pairs, for the inbox's suggestions.
- `budget_range(today)`: the months a client keeps. `category_month_sums`: spending per
  category and month, on-budget accounts only, through the category mapping; the series reports
  draw. `budget_input` and `budget_months` run `fgbudget-actual-math`; `budget_month(month,
  today)` computes one month from the start of the range, as the client does. A budget whose
  `budgetType` preference is `tracking` is refused (`ensure_envelope_budget`): its client keeps
  months in `reflect_budgets` with formulas fgbudget does not implement.
- `uncategorized_month_sums`: the Uncategorized pseudo category per month: the rows the
  uncategorized page lists, without starting balances, outflows and inflows apart.
- `rules`, `schedules`: live rows as stored. `preferences(ids)`: the synced settings of those ids
  that hold a value. `rule_context`: the payees, categories, accounts,
  schedules and id mappings rules look up, deleted rows included. `import_rows(account)`: an
  account as import matching reads it, live rows in the view's order and then deleted ones.
  `account_standing(account)`: its cleared sum, oldest imported day and whether it has a
  starting balance, for a bank sync's starting balance.
- `live_row_count`, `closing_balance`, `cleared_balance`, `unreconciled_cleared`, `account_rows`,
  `categorized_transfers`, `starting_balance_payee`, `starting_balance_category`: what
  `fgbudget-changes` reads to close, delete or reconcile an account, bring one on budget and
  write a starting balance, each as upstream reads it.
- `Date`: a calendar day, read and written as `YYYYMMDD` and `YYYY-MM-DD`.

Inputs are validated (ids, search length, ranges, page size) before any statement runs; errors
are `QueryError` and never carry budget data.

## Proof

`tests/it/vectors.rs` loads `tests/vectors/queries.json`, a budget built by upstream's client
(`tests/compat/changes`), into a fresh budget through sync-core and requires balances, lists,
transactions page by page, the uncategorized count, sums, the month range and every figure of
nine months to equal what that client read back. Text search, the filters and the cursor are
fgbudget's own and are tested against the same budget.
