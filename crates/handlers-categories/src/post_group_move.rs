use fgbudget_actual_queries::category_groups;
use fgbudget_changes::move_category_group;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::GroupMoveData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::{change_error, read_error};

/// Moves an expense group before another or last. Income is listed apart from the expense
/// groups, so a place among them means nothing for it.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: GroupMoveData,
) -> Result<ResponseData<()>, ApiError> {
    let before = data.before_id.as_deref();
    let live = budget.db().await?;
    let groups = category_groups(live).await.map_err(read_error)?;
    let is_income = |group: &str| groups.iter().any(|g| g.id == group && g.is_income);
    if is_income(id) || before.is_some_and(is_income) {
        return Err(ApiError::invalid("The income group keeps its place"));
    }
    let changes = move_category_group(live, id, before).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
