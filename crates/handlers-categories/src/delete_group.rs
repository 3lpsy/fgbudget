use fgbudget_actual_queries::category_groups;
use fgbudget_changes::delete_category_group;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers_rules::retargeted;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::delete::move_error;

/// Deletes an expense group and each of its categories, as `categories::delete` does one. A
/// budget keeps its income group: Actual has nowhere to put income without it.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    move_to: Option<&str>,
) -> Result<ResponseData<()>, ApiError> {
    let now = budget.now();
    let live = budget.db().await?;
    let groups = category_groups(live).await.map_err(read_error)?;
    if groups.iter().any(|group| group.id == id && group.is_income) {
        return Err(ApiError::invalid("The income group cannot be deleted"));
    }
    let gone: Vec<String> = groups
        .iter()
        .filter(|group| group.id == id)
        .flat_map(|group| group.categories.iter().map(|category| category.id.clone()))
        .collect();
    let mut changes = delete_category_group(live, now, id, move_to)
        .await
        .map_err(move_error)?;
    changes.extend(retargeted(live, &gone, move_to).await?);
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(()))
}
