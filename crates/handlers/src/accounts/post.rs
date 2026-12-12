use fgbudget_changes::{NewAccount, create_account, new_id};
use fgbudget_extractors::OpenBudget;
use fgbudget_orm::DbConnection;
use fgbudget_queries::set_account_kind;
use fgbudget_wire::{AccountData, AccountStoreData, AccountSyncData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::errors::change_error;

/// Opens an account as a client does: the account, its transfer payee and, with a balance,
/// the starting-balance transaction dated today. Its kind is fgbudget's own note beside the
/// file, written after the change: no Actual client sees it.
pub async fn handle(
    db: &DbConnection,
    budget: &mut OpenBudget<'_>,
    data: AccountStoreData,
) -> Result<ResponseData<AccountData>, ApiError> {
    let now = budget.now();
    let account = NewAccount {
        id: new_id(),
        name: data.name.trim().to_owned(),
        offbudget: !data.on_budget,
        balance: data.starting_balance,
    };
    let changes = create_account(budget.db().await?, now, &account).await;
    budget.emit(&changes.map_err(change_error)?).await?;
    set_account_kind(db, &budget.file().id, &account.id, data.kind.as_str()).await?;
    let has_balance = account.balance != 0;
    Ok(ResponseData::from_data(AccountData {
        id: account.id,
        name: account.name,
        kind: data.kind,
        on_budget: data.on_budget,
        closed: false,
        balance: account.balance,
        cleared_balance: account.balance,
        uncleared_count: 0,
        pending_count: 0,
        last_reconciled: None,
        updated: has_balance.then(|| now.today.to_string()),
        sync: AccountSyncData::manual(),
    }))
}
