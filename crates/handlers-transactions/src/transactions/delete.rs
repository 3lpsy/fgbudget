use fgbudget_changes::delete_transaction;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::change_error;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_halves_unlocked, unlocked};
use super::filed::close_filed;

/// Deletes a transaction: a split with its parts, a transfer with its other half. Its open
/// inbox question closes with it.
pub async fn handle(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let row = unlocked(live, id).await?;
    ensure_halves_unlocked(live, &row).await?;
    let changes = delete_transaction(live, id).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    close_filed(state, &file_id, &[id.to_owned()]).await?;
    Ok(ResponseData::from_data(()))
}
