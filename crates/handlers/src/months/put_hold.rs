use fgbudget_actual_math::Month;
use fgbudget_changes::{ensure_month_kept, set_hold};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::HoldPutData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::get::ensure_near;
use crate::errors::change_error;

/// Sets what a month holds for the next one, replacing what it held, by hand or automatic.
/// One change, so a month is never left between two holds.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    month: Month,
    data: HoldPutData,
) -> Result<ResponseData<()>, ApiError> {
    let now = budget.now();
    ensure_near(month, now.today, budget.settings().views.months_ahead)?;
    let live = budget.db().await?;
    let kept = ensure_month_kept(live, now.today, month).await;
    kept.map_err(change_error)?;
    let changes = set_hold(live, now.today, month, data.amount).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
