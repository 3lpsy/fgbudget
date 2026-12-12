use fgbudget_actual_queries::{account_activity, account_balances};
use fgbudget_bank_sync_api::BankService;
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_queries::account_kinds;
use fgbudget_wire::{AccountData, AccountKind, AccountSyncData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{count, default_kind};
use crate::bank::account_sync;
use crate::errors::read_error;

/// Every live account, closed ones included, on budget first and then in the client's order,
/// each with how its bank link stands when bank sync feeds it.
pub async fn handle(
    db: &DbConnection,
    budget: &mut ReadBudget<'_>,
    bank: Option<&dyn BankService>,
) -> Result<ResponseData<Vec<AccountData>>, ApiError> {
    let mut linked = account_sync(bank, &budget.file().id).await?;
    let kinds = account_kinds(db, &budget.file().id).await?;
    // Two sums over every transaction, asked for by every page: kept until a write.
    let sums = budget
        .remembered("account-sums".to_owned(), async |live: &DbConnection| {
            let balances = account_balances(live).await.map_err(read_error)?;
            let activity = account_activity(live).await.map_err(read_error)?;
            Ok((balances, activity))
        })
        .await?;
    let (mut balances, activity) = (sums.0.clone(), &sums.1);
    // Stable, so each half keeps the client's order.
    balances.sort_by_key(|balance| balance.account.offbudget);
    let mut accounts = Vec::with_capacity(balances.len());
    for balance in balances {
        let (total, account) = (balance.total(), balance.account);
        let activity = activity.get(&account.id).copied().unwrap_or_default();
        let on_budget = !account.offbudget;
        let kind = kinds
            .get(&account.id)
            .and_then(|kind| AccountKind::parse(kind));
        // The app stores the moment of a reconciliation; the list shows its day here.
        let reconciled_at = account
            .last_reconciled
            .and_then(|at| at.parse::<i64>().ok());
        let last_reconciled = reconciled_at.and_then(|at| budget.date_of_millis(at));
        let mut sync = linked
            .remove(&account.id)
            .unwrap_or_else(AccountSyncData::manual);
        sync.difference = sync
            .bank_balance
            .map(|bank| bank.saturating_sub(balance.cleared));
        accounts.push(AccountData {
            sync,
            id: account.id,
            name: account.name,
            kind: kind.unwrap_or_else(|| default_kind(on_budget)),
            on_budget,
            closed: account.closed,
            balance: total,
            cleared_balance: balance.cleared,
            uncleared_count: count(activity.uncleared),
            pending_count: count(activity.pending),
            last_reconciled: last_reconciled.map(|date| date.to_string()),
            updated: activity.newest.map(|date| date.to_string()),
        });
    }
    Ok(ResponseData::from_data(accounts))
}
