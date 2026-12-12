use fgbudget_actual_queries::{closing_balance, live_row_count};
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use crate::base::{
    ChangeError, Now, ensure_id, flag, live_account, tombstone, transfer_payee, update,
};
use crate::transactions::{NewTransaction, insert_transaction};

/// Where a closed account's balance goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseTransfer {
    pub account: String,
    /// Kept only when exactly one of the two accounts is off budget.
    pub category: Option<String>,
    /// The id of the closing transaction.
    pub transaction_id: String,
}

const CLOSING_NOTES: &str = "Closing account";

/// Upstream's `closeAccount`. An account with no transactions is deleted instead (its payee
/// stays). Otherwise `closed` = 1, and a balance other than zero needs `transfer`: a cleared
/// transfer of the balance to that account, dated today, noted "Closing account". Closing a
/// closed account changes nothing: the result is empty.
pub async fn close_account<C: ConnectionTrait>(
    db: &C,
    now: Now,
    id: &str,
    transfer: Option<&CloseTransfer>,
) -> Result<Vec<Change>, ChangeError> {
    let account = live_account(db, id).await?;
    if let Some(transfer) = transfer {
        ensure_id(&transfer.account)?;
        ensure_id(&transfer.transaction_id)?;
        if transfer.account == id {
            return Err(ChangeError::Invalid(
                "an account cannot be closed into itself",
            ));
        }
    }
    if account.closed == Some(1) {
        return Ok(Vec::new());
    }
    if live_row_count(db, id).await? == 0 {
        return Ok(vec![tombstone("accounts", id)]);
    }
    let balance = closing_balance(db, id).await?;
    let mut changes = vec![update("accounts", id, vec![("closed", flag(true))])];
    if balance == 0 {
        return Ok(changes);
    }
    let transfer = transfer.ok_or(ChangeError::Refused(
        "an account with a balance needs an account to transfer it to",
    ))?;
    live_account(db, &transfer.account).await?;
    let payee = transfer_payee(db, &transfer.account).await?;
    let closing = NewTransaction {
        schedule: None,
        id: transfer.transaction_id.clone(),
        account: id.to_owned(),
        date: now.today,
        amount: balance
            .checked_neg()
            .ok_or(ChangeError::Invalid("balance out of range"))?,
        payee: Some(payee.id),
        category: transfer.category.clone(),
        notes: Some(CLOSING_NOTES.to_owned()),
        cleared: true,
        imported_id: None,
        imported_payee: None,
        parts: Vec::new(),
    };
    insert_transaction(db, now, now.sort_order(), &closing, false, &mut changes).await?;
    Ok(changes)
}
