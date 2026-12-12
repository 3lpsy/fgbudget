use fgbudget_actual_math::Month;
use fgbudget_changes::reset_hold;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::get::ensure_near;
use crate::errors::change_error;

/// Releases what a month holds for the next one. Nothing held is nothing to do.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    month: Month,
) -> Result<ResponseData<()>, ApiError> {
    let months_ahead = budget.settings().views.months_ahead;
    ensure_near(month, budget.now().today, months_ahead)?;
    let changes = reset_hold(budget.db().await?, month).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
