use fgbudget_changes::{
    SplitPart, TransactionEdit, edit_transaction, new_id, split_transaction, unsplit_transaction,
};
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::{TransactionData, TransactionStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_halves_unlocked, marked, unlocked};
use super::filed::close_filed;
use super::input::{entry, notes};

/// Replaces a transaction with what was entered, in the steps a client takes: a new payee,
/// the split undone when it no longer fits, the fields, then the parts. Each step is a whole
/// change, so a failure between two leaves a valid budget, not a half-written row.
pub async fn handle(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    id: &str,
    data: TransactionStoreData,
) -> Result<ResponseData<TransactionData>, ApiError> {
    let now = budget.now();
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let existing = unlocked(live, id).await?;
    // What reaches the other half of a transfer: its amount, its account, or its end.
    let moves_money = existing.amount != data.amount
        || existing.account.as_deref() != Some(data.account_id.as_str())
        || existing.transfer_account != data.transfer_account_id
        || existing.is_parent;
    if moves_money {
        ensure_halves_unlocked(live, &existing).await?;
    }
    let lookup = Lookup::load(live).await?;
    let entry = entry(&data, &lookup)?;
    budget.emit(&entry.new_payee).await?;

    let is_split = !data.splits.is_empty();
    // What the inbox calls filed: a category of its own, or a split.
    let is_filed = is_split || data.category_id.is_some();
    // A split's amount is its parts': changing it means splitting again from a plain row.
    let keeps_parts = existing.is_parent && is_split && existing.amount == data.amount;
    if existing.is_parent && !keeps_parts {
        let changes = unsplit_transaction(budget.db().await?, id).await;
        budget.emit(&changes.map_err(change_error)?).await?;
    }
    let edit = TransactionEdit {
        account: Some(data.account_id),
        date: Some(entry.date),
        amount: Some(data.amount),
        payee: Some(entry.payee),
        // A split keeps its categories on its parts.
        category: (!is_split).then_some(data.category_id),
        notes: Some(entry.notes),
        cleared: Some(data.cleared),
    };
    let changes = edit_transaction(budget.db().await?, now, id, &edit).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    if is_split {
        // A part in the same place keeps its id, so a client sees an edit, not a new row, and
        // a payee of its own (a transfer or a shop set in an Actual client): only a part that
        // had the split's payee follows the split's.
        let mut before = existing.subtransactions.iter();
        let parts = data.splits.into_iter().map(|part| {
            let old = before.next();
            let own = old.and_then(|old| old.payee.clone());
            SplitPart {
                id: old
                    .filter(|_| keeps_parts)
                    .map_or_else(new_id, |old| old.id.clone()),
                amount: part.amount,
                payee: own.filter(|payee| Some(payee) != existing.payee.as_ref()),
                category: part.category_id,
                notes: notes(&part.notes),
            }
        });
        let parts: Vec<SplitPart> = parts.collect();
        let changes = split_transaction(budget.db().await?, now, id, &parts).await;
        budget.emit(&changes.map_err(change_error)?).await?;
    }
    if is_filed {
        close_filed(state, &file_id, &[id.to_owned()]).await?;
    }
    Ok(ResponseData::from_data(
        marked(&state.db, budget, id).await?,
    ))
}
