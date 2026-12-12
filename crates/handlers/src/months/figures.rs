use std::sync::Arc;

use fgbudget_actual_math::{Month, MonthBudget};
use fgbudget_actual_queries::budget_months;
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_wire_meta::ApiError;

use crate::errors::read_error;

/// The figures of `first` through `last`, computed from `first` on. They add up every
/// transaction of those months, so one answer serves every reader until the budget changes.
pub async fn months_from(
    budget: &mut ReadBudget<'_>,
    first: Month,
    last: Month,
) -> Result<Arc<Vec<MonthBudget>>, ApiError> {
    let key = format!("months:{first}:{last}");
    let compute =
        async |live: &DbConnection| budget_months(live, first, last).await.map_err(read_error);
    budget.remembered(key, compute).await
}
