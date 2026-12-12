use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::validate::validate_id;

/// A month's totals, with `fgbudget-actual-math`'s names and signs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthSummaryData {
    pub total_income: i64,
    pub from_last_month: i64,
    pub income_available: i64,
    pub last_month_overspent: i64,
    pub total_budgeted: i64,
    pub for_next_month: i64,
    pub held: i64,
    pub to_budget: i64,
    /// Every expense group's spending and the Uncategorized pseudo category's: an Actual
    /// client's total without the second.
    pub total_spent: i64,
    pub total_balance: i64,
}

/// The Uncategorized pseudo category in a month: computed, no stored category. It has no
/// budgeted amount and no balance, and only `spent` is in a total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UncategorizedData {
    /// The reserved id, never a stored category's.
    pub id: String,
    pub name: String,
    /// Always true: what tells this row from a stored category.
    pub pseudo: bool,
    /// Outflows without a category, zero or negative; part of `summary.total_spent`.
    pub spent: i64,
    pub count: u32,
    /// Inflows without a category, zero or positive; in no total until they are filed.
    pub received: i64,
    pub received_count: u32,
    pub previous_spent: i64,
    pub average_spent: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomeCategoryData {
    pub id: String,
    pub name: String,
    pub hidden: bool,
    pub received: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomeGroupData {
    pub id: String,
    pub name: String,
    pub received: i64,
    pub categories: Vec<IncomeCategoryData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseCategoryData {
    pub id: String,
    pub name: String,
    pub hidden: bool,
    pub budgeted: i64,
    pub spent: i64,
    pub balance: i64,
    pub carryover: bool,
    pub previous_spent: i64,
    pub average_spent: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseGroupData {
    pub id: String,
    pub name: String,
    pub hidden: bool,
    pub budgeted: i64,
    pub spent: i64,
    pub balance: i64,
    pub previous_spent: i64,
    pub average_spent: i64,
    pub categories: Vec<ExpenseCategoryData>,
}

/// The household's goal and what the month gave it: `saved` is the group's budgeted amount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingsGoalData {
    pub group_id: String,
    pub target: i64,
    pub saved: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetMonthData {
    pub month: String,
    pub summary: MonthSummaryData,
    pub goal: Option<SavingsGoalData>,
    pub income: IncomeGroupData,
    pub groups: Vec<ExpenseGroupData>,
    /// Beside the groups, in none of them.
    pub uncategorized: UncategorizedData,
}

impl ResponsableData for BudgetMonthData {}

/// What to change of one category in one month; a field left out stays as it is.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonthCategoryUpdateData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 0, message = "A budgeted amount is zero or more"))]
    pub budgeted: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carryover: Option<bool>,
}

/// Budgeted money moving within a month. A `null` side is the month's to budget.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveMoneyData {
    #[validate(custom(function = "validate_id"))]
    pub from_category_id: Option<String>,
    #[validate(custom(function = "validate_id"))]
    pub to_category_id: Option<String>,
    #[validate(range(min = 1, message = "The amount to move is more than zero"))]
    pub amount: i64,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavingsGoalStoreData {
    #[validate(custom(function = "validate_id"))]
    pub group_id: String,
    #[validate(range(min = 1, message = "A savings target is more than zero"))]
    pub target: i64,
}

/// The body of the goal's PUT: a goal to set, or `null` to remove it.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SavingsGoalPutData(pub Option<SavingsGoalStoreData>);

impl Validate for SavingsGoalPutData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        self.0.as_ref().map_or(Ok(()), Validate::validate)
    }
}

/// What a month holds back for the next one, replacing what it held.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldPutData {
    #[validate(range(min = 1, message = "The amount to hold is more than zero"))]
    pub amount: i64,
}
