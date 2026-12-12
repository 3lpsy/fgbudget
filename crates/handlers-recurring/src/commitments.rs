use chrono::NaiveDate;
use fgbudget_actual_math::Month;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_recurring::commitments;
use fgbudget_wire::{RecurringCommitmentData, RecurringCommitmentsData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{due_data, items};

fn bounds(month: Month) -> Option<(NaiveDate, NaiveDate)> {
    let first = NaiveDate::from_ymd_opt(i32::try_from(month.year()).ok()?, month.month(), 1)?;
    let next = first.checked_add_months(chrono::Months::new(1))?;
    Some((first, next.pred_opt()?))
}

/// What each category has committed to recurring items in a month, and which bills are
/// still due in it. Empty while the feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    month: Month,
) -> Result<ResponseData<RecurringCommitmentsData>, ApiError> {
    let mut answer = RecurringCommitmentsData {
        enabled: state.recurring.settings.enabled,
        month: month.to_string(),
        categories: Vec::new(),
    };
    if !answer.enabled {
        return Ok(ResponseData::from_data(answer));
    }
    let month_days = bounds(month).ok_or_else(|| ApiError::invalid("month"))?;
    let mut budget = scope.read().await?;
    let (found, lookup, today) = items(state, &mut budget).await?;
    let listed = commitments(&found, today, month_days);
    answer.categories = listed
        .iter()
        .map(|commitment| RecurringCommitmentData {
            category_id: commitment.category.clone(),
            committed: commitment.committed,
            due: commitment
                .due
                .iter()
                .map(|due| due_data(due, &found, &lookup))
                .collect(),
        })
        .collect();
    Ok(ResponseData::from_data(answer))
}
