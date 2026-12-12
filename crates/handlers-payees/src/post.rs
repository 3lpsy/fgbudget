use fgbudget_changes::{create_payee, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::{PayeeData, PayeeStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_free;

pub async fn handle(
    budget: &mut OpenBudget<'_>,
    data: PayeeStoreData,
) -> Result<ResponseData<PayeeData>, ApiError> {
    let (id, name) = (new_id(), data.name.trim().to_owned());
    let lookup = Lookup::load(budget.db().await?).await?;
    ensure_free(&lookup, &name, None)?;
    let changes = create_payee(&id, &name).map_err(change_error)?;
    budget.emit(&changes).await?;
    Ok(ResponseData::from_data(PayeeData {
        id,
        name,
        transaction_count: 0,
        last_used: None,
        rule_category_name: None,
    }))
}
