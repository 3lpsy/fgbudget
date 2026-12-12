use fgbudget_actual_queries::{cleared_balance, unreconciled_cleared};
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use crate::base::{
    ChangeError, Now, ensure_amount, ensure_id, flag, insert, int, live_account, number, text,
    update,
};

const ADJUSTMENT_NOTES: &str = "Reconciliation balance adjustment";

/// The app's reconcile (desktop-client/src/accounts/reconciliation.ts): a cleared adjustment
/// `adjustment_id` dated today when the cleared balance differs from the statement, then every
/// cleared, unreconciled row, parts included, locked (`reconciled` = 1), and the account's
/// `last_reconciled` set to the time in milliseconds as text.
pub async fn reconcile_account<C: ConnectionTrait>(
    db: &C,
    now: Now,
    account: &str,
    statement_balance: i64,
    adjustment_id: &str,
) -> Result<Vec<Change>, ChangeError> {
    ensure_amount(statement_balance)?;
    ensure_id(adjustment_id)?;
    live_account(db, account).await?;
    let cleared = cleared_balance(db, account).await?;
    let difference = statement_balance
        .checked_sub(cleared)
        .ok_or(ChangeError::Invalid("statement balance out of range"))?;
    let mut changes = Vec::new();
    if difference != 0 {
        ensure_amount(difference)?;
        let columns = vec![
            ("acct", text(account)),
            ("amount", int(difference)),
            ("date", int(now.today.to_yyyymmdd())),
            ("notes", text(ADJUSTMENT_NOTES)),
            ("cleared", flag(true)),
            ("reconciled", flag(false)),
            ("sort_order", number(now.sort_order())),
            ("isParent", flag(false)),
            ("isChild", flag(false)),
            ("starting_balance_flag", flag(false)),
        ];
        changes.push(insert("transactions", adjustment_id, columns));
        changes.push(update(
            "transactions",
            adjustment_id,
            vec![("reconciled", flag(true))],
        ));
    }
    for id in unreconciled_cleared(db, account).await? {
        changes.push(update(
            "transactions",
            &id,
            vec![("reconciled", flag(true))],
        ));
    }
    let stamp = text(now.millis.to_string());
    changes.push(update(
        "accounts",
        account,
        vec![("last_reconciled", stamp)],
    ));
    Ok(changes)
}
