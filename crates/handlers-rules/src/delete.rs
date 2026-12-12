use fgbudget_changes::delete_rule;
use fgbudget_extractors::OpenBudget;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::errors::change_error;

/// Deletes a rule. One a schedule runs on is refused, as a client refuses it.
pub async fn handle(budget: &mut OpenBudget<'_>, id: &str) -> Result<ResponseData<()>, ApiError> {
    let changes = delete_rule(budget.db().await?, id).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
