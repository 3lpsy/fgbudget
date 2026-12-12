use async_trait::async_trait;

use super::Outcome;
use crate::{BudgetMonth, HoldInput, Month, MonthCategoryPatch, MoveMoney, SavingsGoalInput};

#[async_trait(?Send)]
pub trait MonthApi {
    async fn budget_month(&self, month: Month) -> Outcome<BudgetMonth>;
    async fn update_month_category(
        &self,
        month: Month,
        category_id: &str,
        patch: MonthCategoryPatch,
    ) -> Outcome;
    async fn move_money(&self, month: Month, transfer: MoveMoney) -> Outcome;
    /// Keeps part of the month's to budget for the next month.
    async fn hold_for_next_month(&self, month: Month, hold: HoldInput) -> Outcome;
    async fn reset_hold(&self, month: Month) -> Outcome;
    async fn set_savings_goal(&self, goal: Option<SavingsGoalInput>) -> Outcome;
}
