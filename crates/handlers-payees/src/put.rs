use fgbudget_changes::rename_payee;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::PayeeStoreData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_free;

/// Renames a payee. A transfer payee is named by its account and is refused.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: PayeeStoreData,
) -> Result<ResponseData<()>, ApiError> {
    let name = data.name.trim();
    let live = budget.db().await?;
    ensure_free(&Lookup::load(live).await?, name, Some(id))?;
    let changes = rename_payee(live, id, name).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
