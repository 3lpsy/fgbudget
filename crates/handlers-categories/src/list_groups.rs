use fgbudget_actual_queries::category_groups;
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_wire::CategoryGroupData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::group_data;

/// Every live group with its categories, in the order a client shows them.
pub async fn handle(
    budget: &mut ReadBudget<'_>,
) -> Result<ResponseData<Vec<CategoryGroupData>>, ApiError> {
    let groups = category_groups(budget.db().await?).await;
    let groups = groups.map_err(read_error)?;
    Ok(ResponseData::from_data(
        groups.into_iter().map(group_data).collect(),
    ))
}
