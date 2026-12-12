use crate::Month;

/// One month as a client shows it. Groups and categories keep the input's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthBudget {
    pub month: Month,
    pub summary: MonthSummary,
    pub groups: Vec<GroupFigures>,
}

/// The month's totals. Field names follow upstream's API; the cell each one is read from is
/// given because the two differ in places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthSummary {
    /// `total-income`: transactions in the first income group's categories.
    pub total_income: i64,
    /// `from-last-month`: last month's to budget plus what last month held.
    pub from_last_month: i64,
    /// `available-funds`: `total_income + from_last_month`.
    pub income_available: i64,
    /// `last-month-overspent`: zero or negative.
    pub last_month_overspent: i64,
    /// `total-budgeted`: the budgeted amounts negated, so negative when money is budgeted.
    pub total_budgeted: i64,
    /// `buffered`: the amount held by hand. This is what upstream's API calls `forNextMonth`.
    pub for_next_month: i64,
    /// `buffered-auto`: received this month in income categories flagged for auto hold.
    pub auto_hold: i64,
    /// `buffered-selected`: what is actually held, `for_next_month` unless it is 0, then `auto_hold`.
    pub held: i64,
    /// `to-budget`: `income_available + last_month_overspent + total_budgeted - held`.
    pub to_budget: i64,
    /// `total-spent`: over expense groups; spending is negative.
    pub total_spent: i64,
    /// `total-leftover`: the sum of every expense category's balance.
    pub total_balance: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupFigures {
    Income(IncomeGroup),
    Expense(ExpenseGroup),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomeGroup {
    pub id: String,
    pub hidden: bool,
    pub received: i64,
    pub categories: Vec<IncomeCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomeCategory {
    pub id: String,
    pub hidden: bool,
    pub received: i64,
    /// The month's carryover flag, which on an income category the app calls auto hold.
    pub auto_hold: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpenseGroup {
    pub id: String,
    pub hidden: bool,
    pub budgeted: i64,
    /// Negative for spending, positive when refunds exceed it.
    pub spent: i64,
    pub balance: i64,
    pub categories: Vec<ExpenseCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpenseCategory {
    pub id: String,
    pub hidden: bool,
    pub budgeted: i64,
    pub spent: i64,
    /// `leftover`: budgeted plus spent plus what last month's balance carries in.
    pub balance: i64,
    /// Rollover overspending: a negative balance stays in the category next month.
    pub carryover: bool,
}
