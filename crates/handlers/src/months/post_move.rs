use fgbudget_actual_math::Month;
use fgbudget_changes::{budget_from_available, ensure_month_kept, move_budget};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::MoveMoneyData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::get::ensure_near;
use crate::errors::change_error;

/// Moves budgeted money within a month: between two categories, from one back to the month's
/// to budget, or from to budget into one.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    month: Month,
    data: MoveMoneyData,
) -> Result<ResponseData<()>, ApiError> {
    let now = budget.now();
    ensure_near(month, now.today, budget.settings().views.months_ahead)?;
    let (from, to) = (data.from_category_id, data.to_category_id);
    if from == to {
        return Err(ApiError::invalid("Money moves between two different sides"));
    }
    let live = budget.db().await?;
    let kept = ensure_month_kept(live, now.today, month).await;
    kept.map_err(change_error)?;
    let changes = match (from.as_deref(), to.as_deref()) {
        (Some(from), to) => move_budget(live, now, month, from, to, data.amount).await,
        (None, Some(to)) => budget_from_available(live, month, to, data.amount).await,
        (None, None) => Ok(Vec::new()),
    };
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
