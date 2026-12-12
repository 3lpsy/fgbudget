use fgbudget_changes::move_category;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::CategoryMoveData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::delete::move_error;

/// Moves a category as a client's drag does: into a group of its own kind, before one of
/// that group's categories or last.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: CategoryMoveData,
) -> Result<ResponseData<()>, ApiError> {
    let live = budget.db().await?;
    let changes = move_category(live, id, &data.group_id, data.before_id.as_deref()).await;
    budget.emit(&changes.map_err(move_error)?).await?;
    Ok(ResponseData::from_data(()))
}
