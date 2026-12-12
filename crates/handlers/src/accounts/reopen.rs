use fgbudget_changes::reopen_account;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::errors::change_error;

/// Opens a closed account again. One that is open stays as it is.
pub async fn handle(budget: &mut OpenBudget<'_>, id: &str) -> Result<ResponseData<()>, ApiError> {
    let changes = reopen_account(budget.db().await?, id).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
