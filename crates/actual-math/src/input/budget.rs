use crate::Month;

/// Everything the figures depend on. Rows that name a category not listed, or a month outside
/// the range, are ignored, as the client ignores them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetInput {
    /// The first month the client builds: three months before the earliest transaction. The
    /// month before it counts as empty, whatever rows exist for it.
    pub first_month: Month,
    pub last_month: Month,
    /// Live groups (`tombstone = 0`) in display order: `is_income`, `sort_order`, `id`.
    pub groups: Vec<Group>,
    /// Live categories in display order: `sort_order`, `id`. One whose group is not listed is
    /// left out, as the client leaves out a category of a deleted group.
    pub categories: Vec<Category>,
    /// `zero_budgets`.
    pub budgets: Vec<BudgetRow>,
    /// Transaction sums per category and month.
    pub sums: Vec<SumRow>,
    /// `zero_budget_months`.
    pub holds: Vec<HoldRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: String,
    pub is_income: bool,
    /// Carried to the output only: a hidden group counts like any other.
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    /// `categories.cat_group`.
    pub group: String,
    pub is_income: bool,
    /// Carried to the output only: a hidden category counts like any other.
    pub hidden: bool,
}

/// One `zero_budgets` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetRow {
    pub month: Month,
    pub category: String,
    /// `amount`, with NULL read as 0. Ignored for an income category.
    pub amount: i64,
    /// `carryover = 1`: rollover overspending for an expense category, auto hold for an income one.
    pub carryover: bool,
}

/// `SUM(amount)` of one category's transactions in one month, over
/// `v_transactions_internal_alive` joined to accounts with `offbudget = 0`. Spending is negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SumRow {
    pub month: Month,
    pub category: String,
    pub amount: i64,
}

/// One `zero_budget_months` row: the amount held for next month by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldRow {
    pub month: Month,
    pub buffered: i64,
}
