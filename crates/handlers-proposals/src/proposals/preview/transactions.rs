use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_transactions::transactions::bulk::{
    Loaded, category_skips, category_targets,
};
use fgbudget_handlers_transactions::transactions::{entry, transaction_data};
use fgbudget_wire::{
    BulkActionData, BulkSkipReason, ProposalActionData, TransactionBulkData, TransactionStoreData,
};
use fgbudget_wire_meta::ApiError;

use super::rows::{Preview, Rows, named_row, transaction_row};

fn count(many: u32) -> String {
    if many == 1 {
        "1 transaction".to_owned()
    } else {
        format!("{many} transactions")
    }
}

/// The bulk request a `set_category` proposal stands for.
pub(crate) fn category_request(ids: &[String], category_id: Option<&str>) -> TransactionBulkData {
    TransactionBulkData {
        ids: ids.to_vec(),
        filter: None,
        action: BulkActionData::SetCategory {
            category_id: category_id.map(str::to_owned),
        },
    }
}

/// Each named transaction with the category it has and the one it would get, and the rows
/// read for it: an approval writes over those, so what was previewed is what is changed.
pub(super) async fn set_category(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    (ids, category_id): (&[String], Option<&str>),
) -> Result<(Preview, Loaded), ApiError> {
    let request = category_request(ids, category_id);
    let loaded = category_targets(state, budget, &request).await?;
    let lookup = &loaded.lookup;
    let wanted = category_id.and_then(|id| lookup.category_name(id));
    let skips = category_skips(&loaded, category_id);
    let mut rows = Rows::default();
    for (target, skipped) in loaded.targets.iter().zip(skips) {
        let Some(row) = &target.row else {
            rows.skip(named_row(&target.id, ""), BulkSkipReason::NotFound);
            continue;
        };
        let shown = transaction_data(row.clone(), lookup);
        match skipped {
            Some(reason) => rows.skip(transaction_row(&shown), reason),
            // Already there: nothing changes, so nothing is shown or counted.
            None if shown.category_id.as_deref() == category_id => {}
            None => {
                let change = (shown.category_name.clone(), wanted.clone());
                rows.change(transaction_row(&shown), "Category", change);
            }
        }
    }
    let summary = match &wanted {
        Some(name) => format!("Set category to {name} on {}", count(rows.affected())),
        None => format!("Remove the category from {}", count(rows.affected())),
    };
    Ok((rows.finish(action, summary)?, loaded))
}

/// The transaction as it would be entered, checked as `POST /transactions` checks it.
pub(super) async fn create_transaction(
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    data: &TransactionStoreData,
) -> Result<Preview, ApiError> {
    let lookup = Lookup::load(budget.db().await?).await?;
    entry(data, &lookup)?;
    let account = lookup.account_name(&data.account_id);
    let account = account.ok_or_else(|| ApiError::not_found("Account not found"))?;
    let other = data.transfer_account_id.as_deref();
    let label = match other.and_then(|id| lookup.account_name(id)) {
        Some(other) if data.amount > 0 => format!("Transfer from {other}"),
        Some(other) => format!("Transfer to {other}"),
        None => data.payee_name.trim().to_owned(),
    };
    let mut row = named_row("", &label);
    row.date = Some(data.date.clone());
    row.account = Some(account.clone());
    row.amount = Some(data.amount);
    let category = data.category_id.as_deref();
    let filed = match category.and_then(|id| lookup.category_name(id)) {
        Some(name) => name,
        None if data.splits.is_empty() => "No category".to_owned(),
        None => format!("Split in {} parts", data.splits.len()),
    };
    let mut rows = Rows::default();
    rows.change(row, "New transaction", (None, Some(filed)));
    rows.finish(action, format!("Add a transaction to {account}"))
}
