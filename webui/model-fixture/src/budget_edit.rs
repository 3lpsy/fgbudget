//! What a person changes in a month: a budgeted amount, carryover, money moved.
use async_trait::async_trait;
use fgbudget_actual_math as math;

use crate::backend::FixtureBackend;
use crate::state::{BudgetCell, Outcome, State};
use fgbudget_webui_model::{
    BackendError, BudgetMonth, HoldInput, Month, MonthApi, MonthCategoryPatch, MoveMoney,
    SavingsGoalInput,
};

impl State {
    fn cell(&mut self, month: Month, category_id: &str) -> Outcome<&mut BudgetCell> {
        self.ensure_category(category_id)?;
        if self.is_income_category(category_id) {
            return Err(BackendError::invalid("An income category has no budget"));
        }
        let found = self
            .budgets
            .iter()
            .position(|cell| cell.month == month && cell.category_id == category_id);
        let index = match found {
            Some(index) => index,
            None => {
                // A new cell inherits the flag the category carried last.
                let carryover = self
                    .budgets
                    .iter()
                    .filter(|cell| cell.category_id == category_id && cell.month < month)
                    .max_by_key(|cell| cell.month)
                    .is_some_and(|cell| cell.carryover);
                self.budgets.push(BudgetCell {
                    month,
                    category_id: category_id.to_owned(),
                    amount: 0,
                    carryover,
                });
                self.budgets.len() - 1
            }
        };
        self.budgets.get_mut(index).ok_or(BackendError::NotFound)
    }

    pub fn update_month_category(
        &mut self,
        month: Month,
        category_id: &str,
        patch: MonthCategoryPatch,
    ) -> Outcome {
        if patch
            .budgeted
            .is_some_and(|amount| !(0..=math::MAX_AMOUNT).contains(&amount))
        {
            return Err(BackendError::invalid("A budget is zero or more"));
        }
        let cell = self.cell(month, category_id)?;
        if let Some(budgeted) = patch.budgeted {
            cell.amount = budgeted;
        }
        if let Some(carryover) = patch.carryover {
            cell.carryover = carryover;
            // The flag belongs to the category from this month on.
            for later in self
                .budgets
                .iter_mut()
                .filter(|cell| cell.category_id == category_id && cell.month > month)
            {
                later.carryover = carryover;
            }
        }
        Ok(())
    }

    pub fn move_money(&mut self, month: Month, transfer: MoveMoney) -> Outcome {
        if transfer.amount <= 0 {
            return Err(BackendError::invalid("Enter an amount to move"));
        }
        if transfer.from_category_id == transfer.to_category_id {
            return Err(BackendError::invalid("Choose two different places"));
        }
        if let Some(from) = &transfer.from_category_id {
            self.cell(month, from)?.amount -= transfer.amount;
        }
        if let Some(to) = &transfer.to_category_id {
            self.cell(month, to)?.amount += transfer.amount;
        }
        Ok(())
    }

    /// Holds back `amount` of the month's to budget, on top of nothing: a new hold replaces
    /// the old one, and it cannot be more than the month has to give.
    pub fn hold_for_next_month(&mut self, month: Month, amount: i64) -> Outcome {
        if amount <= 0 {
            return Err(BackendError::invalid("Enter an amount to hold"));
        }
        let summary = self.budget_month(month)?.summary;
        if amount > summary.to_budget + summary.for_next_month {
            return Err(BackendError::invalid(
                "That is more than the month has to budget",
            ));
        }
        self.holds.retain(|(held, _)| *held != month);
        self.holds.push((month, amount));
        Ok(())
    }

    pub fn reset_hold(&mut self, month: Month) -> Outcome {
        self.holds.retain(|(held, _)| *held != month);
        Ok(())
    }

    pub fn set_savings_goal(&mut self, goal: Option<SavingsGoalInput>) -> Outcome {
        if let Some(goal) = &goal
            && (goal.target <= 0
                || !self
                    .groups
                    .iter()
                    .any(|group| group.id == goal.group_id && !group.is_income))
        {
            return Err(BackendError::invalid("A goal needs a group and an amount"));
        }
        self.goal = goal.map(|goal| (goal.group_id, goal.target));
        Ok(())
    }
}

#[async_trait(?Send)]
impl MonthApi for FixtureBackend {
    async fn budget_month(&self, month: Month) -> Outcome<BudgetMonth> {
        self.read(|state| state.budget_month(month))
    }

    async fn update_month_category(
        &self,
        month: Month,
        category_id: &str,
        patch: MonthCategoryPatch,
    ) -> Outcome {
        self.write(|state| state.update_month_category(month, category_id, patch))
    }

    async fn move_money(&self, month: Month, transfer: MoveMoney) -> Outcome {
        self.write(|state| state.move_money(month, transfer))
    }

    async fn hold_for_next_month(&self, month: Month, hold: HoldInput) -> Outcome {
        self.write(|state| state.hold_for_next_month(month, hold.amount))
    }

    async fn reset_hold(&self, month: Month) -> Outcome {
        self.write(|state| state.reset_hold(month))
    }

    async fn set_savings_goal(&self, goal: Option<SavingsGoalInput>) -> Outcome {
        self.write(|state| state.set_savings_goal(goal))
    }
}
