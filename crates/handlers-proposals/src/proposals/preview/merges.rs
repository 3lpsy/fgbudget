use fgbudget_actual_queries::transaction;
use fgbudget_changes::StoredTransaction;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::merge_error;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_transactions::transactions::transaction_data;
use fgbudget_merge::{Snapshot, planned_link, planned_merge};
use fgbudget_wire::{ProposalActionData, TransactionData};
use fgbudget_wire_meta::ApiError;

use super::rows::{Preview, Rows, transaction_row};

// The budget stores a day as the number YYYYMMDD.
fn day(date: Option<i64>) -> Option<String> {
    let date = date?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        date / 10_000,
        date / 100 % 100,
        date % 100
    ))
}

async fn shown(
    budget: &mut OpenBudget<'_>,
    lookup: &Lookup,
    id: &str,
) -> Result<TransactionData, ApiError> {
    let row = transaction(budget.db().await?, id).await;
    let row = row.map_err(read_error)?;
    let row = row.ok_or_else(|| ApiError::not_found("Transaction not found"))?;
    Ok(transaction_data(row, lookup))
}

// What the kept row becomes, field by field. A transfer's payee is its account, shown as is.
fn kept_changes(
    rows: &mut Rows,
    before: &TransactionData,
    after: &StoredTransaction,
    lookup: &Lookup,
) {
    let row = || transaction_row(before);
    if before.amount != after.amount {
        rows.amount(row(), "Amount", (before.amount, after.amount));
    }
    let date = day(after.date);
    if date.as_deref() != Some(before.date.as_str()) {
        rows.change(row(), "Date", (Some(before.date.clone()), date));
    }
    if before.category_id != after.category {
        let category = after.category.as_deref();
        let name = category.and_then(|id| lookup.category_name(id));
        rows.change(row(), "Category", (before.category_name.clone(), name));
    }
    if before.transfer_account_id.is_none() && before.payee_id != after.payee {
        let payee = after.payee.as_ref().and_then(|id| lookup.payees.get(id));
        let name = payee.map(|payee| payee.name.clone());
        rows.change(row(), "Payee", (Some(before.payee_name.clone()), name));
    }
    let notes = after.notes.clone().unwrap_or_default();
    if before.notes != notes {
        rows.change(row(), "Notes", (Some(before.notes.clone()), Some(notes)));
    }
}

fn kept_after<'a>(snapshot: &'a Snapshot, id: &str) -> Option<&'a StoredTransaction> {
    snapshot.after.iter().find(|row| row.id == id)
}

/// The kept transaction's fields that change, and the one that goes into it.
pub(super) async fn merge(
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    pair: (&str, &str),
) -> Result<Preview, ApiError> {
    let now = budget.now();
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let snapshot = planned_merge(lease, &file, now, pair).await;
    let snapshot = snapshot.map_err(merge_error)?;
    let lookup = Lookup::load(budget.db().await?).await?;
    let kept = shown(budget, &lookup, &snapshot.kept.row.id).await?;
    let absorbed = shown(budget, &lookup, &snapshot.absorbed.row.id).await?;
    let mut rows = Rows::default();
    let into = format!("{} on {}", kept.payee_name, kept.date);
    rows.change(
        transaction_row(&absorbed),
        "Merged into",
        (None, Some(into)),
    );
    rows.change(transaction_row(&kept), "Kept", (None, None));
    if let Some(after) = kept_after(&snapshot, &kept.id) {
        kept_changes(&mut rows, &kept, after, &lookup);
    }
    rows.finish(action, "Merge two transactions into one".to_owned())
}

/// Both transactions, each becoming one side of the transfer.
pub(super) async fn link(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    pair: (&str, &str),
) -> Result<Preview, ApiError> {
    let now = budget.now();
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let snapshot = planned_link(lease, &file, now, pair, &state.merge).await;
    let snapshot = snapshot.map_err(merge_error)?;
    let lookup = Lookup::load(budget.db().await?).await?;
    let first = shown(budget, &lookup, &snapshot.kept.row.id).await?;
    let second = shown(budget, &lookup, &snapshot.absorbed.row.id).await?;
    let mut rows = Rows::default();
    for (row, other) in [(&first, &second), (&second, &first)] {
        let direction = if row.amount > 0 { "from" } else { "to" };
        let after = format!("Transfer {direction} {}", other.account_name);
        rows.change(
            transaction_row(row),
            "Payee",
            (Some(row.payee_name.clone()), Some(after)),
        );
    }
    let summary = format!(
        "Link two transactions as one transfer between {} and {}",
        first.account_name, second.account_name
    );
    rows.finish(action, summary)
}
