use fgbudget_actual_math::Month;
use fgbudget_changes::{ensure_month_kept, set_budget_amount, set_carryover};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::MonthCategoryUpdateData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::get::ensure_near;
use crate::errors::change_error;

/// Sets what a category is budgeted in a month, whether its overspending rolls over, or both.
/// Two changes, the amount first: each is whole on its own, as a client makes them.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    month: Month,
    category: &str,
    data: MonthCategoryUpdateData,
) -> Result<ResponseData<()>, ApiError> {
    let now = budget.now();
    ensure_near(month, now.today, budget.settings().views.months_ahead)?;
    let kept = ensure_month_kept(budget.db().await?, now.today, month).await;
    kept.map_err(change_error)?;
    if let Some(budgeted) = data.budgeted {
        let live = budget.db().await?;
        let changes = set_budget_amount(live, month, category, budgeted).await;
        budget.emit(&changes.map_err(change_error)?).await?;
    }
    if let Some(carryover) = data.carryover {
        let live = budget.db().await?;
        let changes = set_carryover(live, now.today, month, category, carryover).await;
        budget.emit(&changes.map_err(change_error)?).await?;
    }
    Ok(ResponseData::from_data(()))
}
