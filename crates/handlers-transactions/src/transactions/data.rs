use fgbudget_actual_queries::{Transaction, transaction};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_mail::mark_mail;
use fgbudget_orm::DbConnection;
use fgbudget_wire::{SplitData, TransactionData};
use fgbudget_wire_meta::ApiError;

use crate::merges::mark;

// The client's uncategorized rule for one row: on budget, no category, and not money moving
// between two on-budget accounts.
fn is_uncategorized(row: &Transaction, lookup: &Lookup) -> bool {
    let account = row.account.as_deref().unwrap_or_default();
    let stays_on_budget = row
        .transfer_account
        .as_deref()
        .is_some_and(|other| !lookup.is_offbudget(other));
    row.category.is_none() && !lookup.is_offbudget(account) && !stays_on_budget
}

fn transfer_name(amount: i64, account: &str) -> String {
    let direction = if amount > 0 { "from" } else { "to" };
    format!("Transfer {direction} {account}")
}

/// A transaction as the API shows it: ids with their names, a split with its parts.
pub fn transaction_data(row: Transaction, lookup: &Lookup) -> TransactionData {
    let needs_category = if row.is_parent {
        let mut parts = row.subtransactions.iter();
        parts.any(|part| is_uncategorized(part, lookup))
    } else {
        is_uncategorized(&row, lookup)
    };
    let transfer_account_name = row
        .transfer_account
        .as_deref()
        .map(|id| lookup.account_name(id).unwrap_or_default());
    let (payee_id, payee_name) = match (&transfer_account_name, row.payee) {
        (Some(account), _) => (None, transfer_name(row.amount, account)),
        (None, Some(id)) => {
            let name = lookup.payees.get(&id).map(|payee| payee.name.clone());
            (Some(id), name.unwrap_or_default())
        }
        (None, None) => (None, String::new()),
    };
    let has_transfer_text = row.transfer_id.is_none() && {
        // The payee and what the bank called it, then the bank's own text, which the notes
        // keep. Transfer wording about somebody outside the budget's accounts does not count.
        let own: Vec<&str> = lookup.accounts.values().map(|a| a.name.as_str()).collect();
        let names = [Some(payee_name.as_str()), row.imported_payee.as_deref()];
        let mut names = names.into_iter().flatten();
        names.any(|name| fgbudget_merge::is_transfer_payee(name, &own))
            || row
                .notes
                .as_deref()
                .is_some_and(fgbudget_merge::is_transfer_text)
    };
    let splits = row.subtransactions.into_iter().map(|part| SplitData {
        category_name: part
            .category
            .as_deref()
            .and_then(|id| lookup.category_name(id)),
        category_id: part.category,
        amount: part.amount,
        notes: part.notes.unwrap_or_default(),
    });
    let account_id = row.account.unwrap_or_default();
    let imported = row.imported_id.is_some();
    TransactionData {
        id: row.id,
        date: row.date.to_string(),
        account_name: lookup.account_name(&account_id).unwrap_or_default(),
        account_id,
        payee_id,
        payee_name,
        category_name: row
            .category
            .as_deref()
            .and_then(|id| lookup.category_name(id)),
        category_id: row.category,
        categorized_at: row.categorized_at,
        amount: row.amount,
        notes: row.notes.unwrap_or_default(),
        cleared: row.cleared,
        reconciled: row.reconciled,
        imported,
        // A bank's posted row is imported cleared; an uncleared one had not posted.
        pending: imported && !row.cleared,
        has_transfer_text,
        transfer_transaction_id: row.transfer_id,
        transfer_account_id: row.transfer_account,
        transfer_account_name,
        splits: splits.collect(),
        needs_category,
        merged: None,
        recurring_id: row.schedule,
        mail_id: None,
    }
}

fn missing() -> ApiError {
    ApiError::not_found("Transaction not found")
}

/// The whole transaction with this id. A part of a split is not one: it is reached through
/// its split.
pub(crate) async fn whole(live: &DbConnection, id: &str) -> Result<Transaction, ApiError> {
    let found = transaction(live, id).await.map_err(read_error)?;
    found.filter(|row| !row.is_child).ok_or_else(missing)
}

/// A whole transaction that may still change: a reconciled one is locked.
pub(crate) async fn unlocked(live: &DbConnection, id: &str) -> Result<Transaction, ApiError> {
    let row = whole(live, id).await?;
    if row.reconciled {
        return Err(ApiError::conflict(
            "A reconciled transaction is locked; unlock it in an Actual client first",
        ));
    }
    Ok(row)
}

/// Refuses while the other half of a transfer this transaction (or a part of it) is one side
/// of is reconciled: deleting it or moving its money would change that locked row as well.
pub(crate) async fn ensure_halves_unlocked(
    live: &DbConnection,
    row: &Transaction,
) -> Result<(), ApiError> {
    let legs = std::iter::once(row).chain(&row.subtransactions);
    for other in legs.filter_map(|leg| leg.transfer_id.as_deref()) {
        let half = transaction(live, other).await.map_err(read_error)?;
        if half.is_some_and(|half| half.reconciled) {
            return Err(ApiError::conflict(
                "The other side of this transfer is reconciled; unlock it in an Actual client first",
            ));
        }
    }
    Ok(())
}

/// One whole transaction as the API shows it, with its merges marked.
pub(crate) async fn marked(
    db: &DbConnection,
    budget: &mut ReadBudget<'_>,
    id: &str,
) -> Result<TransactionData, ApiError> {
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    let row = whole(live, id).await?;
    let half = [row.transfer_id.clone()];
    let mut shown = [transaction_data(row, &lookup)];
    mark(db, &file_id, &lookup, &mut shown, &half).await?;
    mark_mail(db, &file_id, &mut shown).await?;
    let [shown] = shown;
    Ok(shown)
}
