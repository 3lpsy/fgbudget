use fgbudget_changes::{create_category_group, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::{CategoryGroupData, GroupStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;

/// Adds an expense group after the last one. A budget keeps its one income group.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    data: GroupStoreData,
) -> Result<ResponseData<CategoryGroupData>, ApiError> {
    let (id, name) = (new_id(), data.name.trim().to_owned());
    let changes = create_category_group(budget.db().await?, &id, &name, false, false).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(CategoryGroupData {
        id,
        name,
        is_income: false,
        hidden: false,
        categories: Vec::new(),
    }))
}
