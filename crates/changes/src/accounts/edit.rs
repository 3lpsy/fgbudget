use fgbudget_actual_queries::categorized_transfers;
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::ConnectionTrait;

use crate::base::{ChangeError, ensure_name, flag, live_account, text, update};

/// Rows: the account's `name`.
pub async fn rename_account<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
) -> Result<Vec<Change>, ChangeError> {
    ensure_name(name)?;
    live_account(db, id).await?;
    Ok(vec![update("accounts", id, vec![("name", text(name))])])
}

/// Upstream's `reopenAccount`. Rows: the account's `closed` = 0.
pub async fn reopen_account<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Change>, ChangeError> {
    live_account(db, id).await?;
    Ok(vec![update("accounts", id, vec![("closed", flag(false))])])
}

/// Upstream's `updateAccount` for the one field the sidebar's halves turn on. An account that
/// comes on budget turns its transfers with on-budget accounts into moves within the budget,
/// which keep no category (upstream's `clearCategory`): left categorized they would count as
/// spending. Rows: the account's `offbudget`, and `category` cleared on those halves.
pub async fn set_account_on_budget<C: ConnectionTrait>(
    db: &C,
    id: &str,
    on_budget: bool,
) -> Result<Vec<Change>, ChangeError> {
    let account = live_account(db, id).await?;
    let columns = vec![("offbudget", flag(!on_budget))];
    let mut changes = vec![update("accounts", id, columns)];
    if on_budget && account.offbudget == Some(1) {
        for half in categorized_transfers(db, id).await? {
            let cleared = vec![("category", Value::Null)];
            changes.push(update("transactions", &half, cleared));
        }
    }
    Ok(changes)
}
