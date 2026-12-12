use fgbudget_webui_money::is_fractional;
use serde::{Deserialize, Serialize};

use super::Id;
use crate::Month;

/// The month's totals, named and signed as `fgbudget-actual-math` computes them: spending and
/// `total_budgeted` are negative, `last_month_overspent` is zero or negative.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthSummary {
    pub total_income: i64,
    pub from_last_month: i64,
    pub income_available: i64,
    pub last_month_overspent: i64,
    pub total_budgeted: i64,
    pub for_next_month: i64,
    pub held: i64,
    pub to_budget: i64,
    pub total_spent: i64,
    pub total_balance: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomeCategory {
    pub id: Id,
    pub name: String,
    pub hidden: bool,
    pub received: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomeGroup {
    pub id: Id,
    pub name: String,
    pub received: i64,
    pub categories: Vec<IncomeCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseCategory {
    pub id: Id,
    pub name: String,
    pub hidden: bool,
    pub budgeted: i64,
    /// Zero or negative.
    pub spent: i64,
    pub balance: i64,
    /// An overspent balance rolls into next month's balance instead of next month's to budget.
    pub carryover: bool,
    /// Last month's `spent`.
    pub previous_spent: i64,
    /// The mean `spent` of the six months before this one.
    pub average_spent: i64,
}

impl ExpenseCategory {
    pub fn is_overspent(&self) -> bool {
        self.balance < 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseGroup {
    pub id: Id,
    pub name: String,
    pub hidden: bool,
    pub budgeted: i64,
    pub spent: i64,
    pub balance: i64,
    pub previous_spent: i64,
    pub average_spent: i64,
    pub categories: Vec<ExpenseCategory>,
}

impl ExpenseGroup {
    pub fn overspent_count(&self) -> usize {
        self.categories
            .iter()
            .filter(|category| !category.hidden && category.is_overspent())
            .count()
    }
}

/// How much the household means to put aside each month, and how much it has this month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingsGoal {
    /// The group whose budgeted amounts count as saved.
    pub group_id: Id,
    pub target: i64,
    pub saved: i64,
}

impl SavingsGoal {
    /// Progress in whole percent, 0 to 100.
    pub fn percent(&self) -> u8 {
        if self.target <= 0 {
            return 0;
        }
        let percent = (i128::from(self.saved.max(0)) * 100 / i128::from(self.target)).min(100);
        u8::try_from(percent).unwrap_or(100)
    }
}

/// The Uncategorized pseudo category of a month: computed, no stored category. It has no
/// budgeted amount and no balance, and is in no group.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uncategorized {
    /// The reserved id, never a stored category's.
    pub id: Id,
    pub name: String,
    pub pseudo: bool,
    /// Outflows without a category, zero or negative; part of `total_spent`.
    pub spent: i64,
    pub count: u32,
    /// Inflows without a category, zero or positive; in no total.
    pub received: i64,
    pub received_count: u32,
    pub previous_spent: i64,
    pub average_spent: i64,
}

impl Uncategorized {
    /// Whether the month has spending to file: the row shows only then.
    pub fn is_shown(&self) -> bool {
        self.count > 0
    }
}

/// One month of the budget, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetMonth {
    pub month: Month,
    pub summary: MonthSummary,
    pub goal: Option<SavingsGoal>,
    pub income: IncomeGroup,
    pub groups: Vec<ExpenseGroup>,
    /// Beside the groups, in none of them.
    pub uncategorized: Uncategorized,
}

impl BudgetMonth {
    /// Whether any figure of the month has cents. A table shows cents on every row or none.
    /// The six-month average does not count: a mean is rarely whole, and it would put cents
    /// on every row of a month that has none.
    pub fn is_with_cents(&self) -> bool {
        let summary = &self.summary;
        let totals = [
            summary.to_budget,
            summary.total_income,
            summary.total_budgeted,
            summary.total_spent,
            self.uncategorized.spent,
            self.uncategorized.previous_spent,
        ];
        let categories = self.groups.iter().flat_map(|group| &group.categories);
        totals.iter().any(|value| is_fractional(*value))
            || categories.into_iter().any(|category| {
                [
                    category.budgeted,
                    category.spent,
                    category.balance,
                    category.previous_spent,
                ]
                .iter()
                .any(|value| is_fractional(*value))
            })
    }

    pub fn category(&self, id: &str) -> Option<&ExpenseCategory> {
        self.groups
            .iter()
            .flat_map(|group| &group.categories)
            .find(|category| category.id == id)
    }
}

/// A change to one category in one month. A field left out keeps its value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthCategoryPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budgeted: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carryover: Option<bool>,
}

/// Moves budgeted money within a month. A missing side is the month's to budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveMoney {
    pub from_category_id: Option<Id>,
    pub to_category_id: Option<Id>,
    /// Positive.
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingsGoalInput {
    pub group_id: Id,
    pub target: i64,
}

/// Money kept out of this month's to budget for the next month. Positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldInput {
    pub amount: i64,
}
