use fgbudget_changes::delete_payee;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;

/// Deletes a payee as a client does: its transactions keep everything but the payee. A
/// transfer payee stands for its account and is refused.
pub async fn handle(budget: &mut OpenBudget<'_>, id: &str) -> Result<ResponseData<()>, ApiError> {
    let changes = delete_payee(budget.db().await?, id).await;
    let changes = changes.map_err(change_error)?;
    if changes.is_empty() {
        return Err(ApiError::conflict("A transfer payee goes with its account"));
    }
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(()))
}
