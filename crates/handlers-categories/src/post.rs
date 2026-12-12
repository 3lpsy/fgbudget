use fgbudget_changes::{create_category, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::{CategoryData, CategoryStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;

/// Adds a category at the top of a group, as a client does.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    data: CategoryStoreData,
) -> Result<ResponseData<CategoryData>, ApiError> {
    let (id, name) = (new_id(), data.name.trim().to_owned());
    let live = budget.db().await?;
    let changes = create_category(live, &id, &name, &data.group_id, false).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(CategoryData {
        id,
        group_id: data.group_id,
        name,
        hidden: false,
    }))
}
