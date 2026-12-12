# fgbudget-actual-math

Envelope budget arithmetic. Upstream computes every budget figure in the client; this crate
computes the same figures from plain rows, so fgbudget's own UI and API show what an Actual
client shows for the same budget. No database, no async, integers only.

- `compute(&BudgetInput) -> Result<Vec<MonthBudget>, MathError>`: one `MonthBudget` per month
  from `first_month` through `last_month`. A month builds on the one before it, and the month
  before `first_month` counts as empty.
- `BudgetInput`: the month range, the live groups and categories in display order, and three
  sparse row lists: `BudgetRow` (`zero_budgets`), `SumRow` (transaction sums per category and
  month) and `HoldRow` (`zero_budget_months`). The caller queries; this crate only adds up.
- `MonthBudget`: a `MonthSummary` (total income, from last month, income available, last month
  overspent, total budgeted, for next month, auto hold, held, to budget, total spent, total
  balance) and per group an `IncomeGroup` (received) or `ExpenseGroup` (budgeted, spent, balance,
  and each category's rollover flag).
- `Month`: a calendar month, read from `202601` or `"2026-01"`.

Signs are upstream's: spending is negative, `total_budgeted` is the budgeted amounts negated,
`last_month_overspent` is zero or negative. Amounts are `i64` minor units. A result past
`MAX_AMOUNT` (2^51 - 1, the client's own limit) is `MathError::OutOfRange`, never a wrapped number.

Rows for a category that is not listed, or a month outside the range, are ignored: the client
ignores them too, which is how a deleted category's budgets and spending drop out. A category
whose group is not listed is left out. `hidden` changes no figure and is only carried through.

## Stricter than upstream

Refused with a `MathError` instead of computed: no income group, a group or category listed
twice, a category whose `is_income` differs from its group's, and two rows for the same category
and month. No client writes any of these.

## Proof

`src/compute/tests.rs` loads `tests/vectors/actual_math.json`, 16 budgets built and computed by
upstream's client (`tests/compat/actual-math`), and requires every figure of every month to be
equal. The formulas are written out in `docs/internal/PROTOCOL.md` section 12.
