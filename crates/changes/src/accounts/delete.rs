use fgbudget_actual_queries::{account_rows, live_row_count};
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::ConnectionTrait;

use crate::base::{ChangeError, live_account, tombstone, transfer_payee, update};

/// Deletes an account, closed or open, with everything in it. With no transactions only the
/// account is tombstoned, as upstream does. Otherwise rows: each live transaction
/// tombstoned, the other half of each transfer unlinked (payee and link cleared, kept in
/// its account), the account and its transfer payee tombstoned.
pub async fn delete_account<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Change>, ChangeError> {
    live_account(db, id).await?;
    if live_row_count(db, id).await? == 0 {
        return Ok(vec![tombstone("accounts", id)]);
    }
    let payee = transfer_payee(db, id).await?;
    let mut changes = Vec::new();
    for row in account_rows(db, id).await? {
        if let Some(other) = row.transfer_id {
            let unlink = vec![
                ("description", Value::Null),
                ("transferred_id", Value::Null),
            ];
            changes.push(update("transactions", &other, unlink));
        }
        changes.push(tombstone("transactions", &row.id));
    }
    changes.push(tombstone("accounts", id));
    changes.push(tombstone("payees", &payee.id));
    Ok(changes)
}
