use fgbudget_changes::{rename_category_group, set_category_group_hidden};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::NameHiddenUpdateData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;

/// Renames a group, hides or shows it, or both, as one change.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: NameHiddenUpdateData,
) -> Result<ResponseData<()>, ApiError> {
    let live = budget.db().await?;
    let mut changes = Vec::new();
    if let Some(name) = &data.name {
        let renamed = rename_category_group(live, id, name.trim()).await;
        changes.extend(renamed.map_err(change_error)?);
    }
    if let Some(hidden) = data.hidden {
        let set = set_category_group_hidden(live, id, hidden).await;
        changes.extend(set.map_err(change_error)?);
    }
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(()))
}
