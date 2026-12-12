use fgbudget_actual_math::{GroupFigures, Month};
use fgbudget_actual_queries::{Date, budget_range, category_groups, shift_month};
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_queries::find_savings_goal;
use fgbudget_wire::{BudgetMonthData, SavingsGoalData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{History, Names, expense_group_data, income_data, summary_data};
use super::figures::months_from;
use super::reserved::note_reserved_names;
use super::uncategorized::{uncategorized_data, uncategorized_from};
use crate::errors::read_error;

/// Refuses a month no budget plans for, so nobody makes the server compute centuries.
/// `months_ahead` is how far past today's month one can be asked for (`views.months_ahead`).
pub fn ensure_near(month: Month, today: Date, months_ahead: u32) -> Result<(), ApiError> {
    let ahead = i32::try_from(months_ahead).unwrap_or(i32::MAX);
    let current = today.budget_month();
    let limit = current.and_then(|current| shift_month(current, ahead));
    if limit.is_ok_and(|limit| month <= limit) {
        Ok(())
    } else {
        Err(ApiError::invalid(format!(
            "A month is at most {months_ahead} months after this one"
        )))
    }
}

/// One month as an Actual client shows it on the server's today, with the household's goal
/// and how each row compares to the months before.
pub async fn handle(
    db: &DbConnection,
    budget: &mut ReadBudget<'_>,
    month: Month,
) -> Result<ResponseData<BudgetMonthData>, ApiError> {
    let today = budget.now().today;
    let views = budget.settings().views;
    ensure_near(month, today, views.months_ahead)?;
    let file_id = budget.file().id.clone();
    let range = {
        let live = budget.db().await?;
        budget_range(live, today).await.map_err(read_error)?
    };
    // The figures of a month depend on where the computation starts: always the range's.
    let first = range.first.min(month);
    let months = months_from(budget, first, month).await?;
    let uncategorized = uncategorized_from(budget, first, month).await?;
    let live = budget.db().await?;
    let groups = category_groups(live).await.map_err(read_error)?;
    let Some((shown, earlier)) = months.split_last() else {
        return Err(ApiError::invalid("A month is written YYYY-MM"));
    };
    note_reserved_names(db, &file_id, &groups).await;
    let names = Names::new(&groups);
    let history = History::new(earlier, views.average_months);
    let expense = shown.groups.iter().filter_map(|group| match group {
        GroupFigures::Expense(group) => Some(expense_group_data(group, &names, &history)),
        GroupFigures::Income(_) => None,
    });
    let expense: Vec<_> = expense.collect();
    // A goal whose group was deleted since is no goal.
    let goal = find_savings_goal(db, &file_id).await?.and_then(|goal| {
        let group = expense.iter().find(|group| group.id == goal.group_id)?;
        Some(SavingsGoalData {
            group_id: goal.group_id,
            target: goal.target,
            saved: group.budgeted,
        })
    });
    let earlier: Vec<Month> = earlier.iter().map(|month| month.month).collect();
    let uncategorized =
        uncategorized_data(&uncategorized, shown.month, &earlier, views.average_months);
    // Spent without a category is still spent. To budget and the balances stay the client's.
    let mut summary = summary_data(&shown.summary);
    summary.total_spent = summary.total_spent.saturating_add(uncategorized.spent);
    Ok(ResponseData::from_data(BudgetMonthData {
        month: shown.month.to_string(),
        summary,
        goal,
        income: income_data(shown, &names),
        groups: expense,
        uncategorized,
    }))
}
