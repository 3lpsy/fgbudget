use fgbudget_changes::{CloseTransfer, close_account, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_wire::CloseAccountData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::errors::change_error;
use crate::lookup::Lookup;

/// Closes an account as a client does: a balance other than zero leaves as a transfer dated
/// today, and an account that never had a transaction is deleted instead.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: CloseAccountData,
) -> Result<ResponseData<()>, ApiError> {
    let now = budget.now();
    let live = budget.db().await?;
    let transfer = match data.transfer_account_id {
        Some(account) => {
            let lookup = Lookup::load(live).await?;
            let Some(target) = lookup.accounts.get(&account) else {
                return Err(ApiError::not_found("Account not found"));
            };
            if target.closed {
                return Err(ApiError::invalid("A balance cannot go to a closed account"));
            }
            Some(CloseTransfer {
                account,
                category: None,
                transaction_id: new_id(),
            })
        }
        None => None,
    };
    let changes = close_account(live, now, id, transfer.as_ref()).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    Ok(ResponseData::from_data(()))
}
