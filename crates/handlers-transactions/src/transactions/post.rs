use fgbudget_changes::{NewPart, NewTransaction, add_transactions, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::{TransactionData, TransactionStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{transaction_data, whole};
use super::input::{entry, notes};

/// Enters a transaction as a client does. A payee typed for the first time is made first, in
/// a change of its own; a transfer gets its other half in the same change as itself.
pub async fn handle(
    budget: &mut OpenBudget<'_>,
    data: TransactionStoreData,
) -> Result<ResponseData<TransactionData>, ApiError> {
    insert(budget, data, new_id()).await
}

/// The caller keeps the same UUID across retries. The exclusive budget lease protects the
/// existence check and the sync change, including when the original row was later deleted.
pub async fn create_once(
    budget: &mut OpenBudget<'_>,
    data: TransactionStoreData,
    id: uuid::Uuid,
) -> Result<ResponseData<TransactionData>, ApiError> {
    let id = id.to_string();
    if fgbudget_actual_queries::is_transaction_id_used(budget.db().await?, &id)
        .await
        .map_err(fgbudget_handlers::errors::read_error)?
    {
        return Err(ApiError::conflict(
            "This transaction ID has already been used",
        ));
    }
    insert(budget, data, id).await
}

async fn insert(
    budget: &mut OpenBudget<'_>,
    data: TransactionStoreData,
    id: String,
) -> Result<ResponseData<TransactionData>, ApiError> {
    let now = budget.now();
    let lookup = Lookup::load(budget.db().await?).await?;
    let entry = entry(&data, &lookup)?;
    budget.emit(&entry.new_payee).await?;
    let parts = data.splits.into_iter().map(|part| NewPart {
        id: new_id(),
        amount: part.amount,
        payee: None,
        category: part.category_id,
        notes: notes(&part.notes),
    });
    let new = NewTransaction {
        schedule: None,
        id,
        account: data.account_id,
        date: entry.date,
        amount: data.amount,
        payee: entry.payee,
        category: data.category_id,
        notes: entry.notes,
        cleared: data.cleared,
        imported_id: None,
        imported_payee: None,
        parts: parts.collect(),
    };
    let live = budget.db().await?;
    let changes = add_transactions(live, now, std::slice::from_ref(&new)).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    let live = budget.db().await?;
    // Read back with the names of what was just made, the new payee among them.
    let lookup = Lookup::load(live).await?;
    let row = whole(live, &new.id).await?;
    Ok(ResponseData::from_data(transaction_data(row, &lookup)))
}
