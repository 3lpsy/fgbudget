use super::month::{Carry, month_budget};
use super::plan::Plan;
use crate::{BudgetInput, MathError, MonthBudget};

/// The figures of every month from `first_month` through `last_month`, in order. Each month
/// builds on the one before, so a later month cannot be computed alone.
pub fn compute(input: &BudgetInput) -> Result<Vec<MonthBudget>, MathError> {
    if input.first_month > input.last_month {
        return Err(MathError::EmptyRange {
            first: input.first_month,
            last: input.last_month,
        });
    }
    let plan = Plan::new(input)?;
    let mut carry = Carry::blank(plan.categories.len());
    let mut months = Vec::new();
    for month in input.first_month.through(input.last_month) {
        let (budget, next) = month_budget(&plan, month, &carry)?;
        months.push(budget);
        carry = next;
    }
    Ok(months)
}
