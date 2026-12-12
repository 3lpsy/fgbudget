use fgbudget_actual_queries::{Date, starting_balance_category, starting_balance_payee};
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use crate::base::{
    ChangeError, Now, ensure_id, flag, insert, int, live_account, new_id, number, opt_text, text,
};
use crate::transactions::ensure_values;

const STARTING_PAYEE: &str = "Starting Balance";

/// A starting balance to write, already validated by its caller.
pub(crate) struct Starting<'a> {
    pub id: &'a str,
    pub account: &'a str,
    pub offbudget: bool,
    pub amount: i64,
    /// `YYYYMMDD`.
    pub date: i64,
}

/// The rows of a starting balance, as upstream writes them for a new account and for a first
/// bank sync: the "Starting Balance" payee if there is none, and a cleared, flagged
/// transaction in the income category "Starting Balances" (none off budget).
pub(crate) async fn starting_rows<C: ConnectionTrait>(
    db: &C,
    now: Now,
    starting: Starting<'_>,
) -> Result<Vec<Change>, ChangeError> {
    let mut changes = Vec::new();
    let payee = match starting_balance_payee(db).await? {
        Some(id) => id,
        None => {
            let id = new_id();
            changes.push(insert("payees", &id, vec![("name", text(STARTING_PAYEE))]));
            changes.push(insert(
                "payee_mapping",
                &id,
                vec![("targetId", text(id.as_str()))],
            ));
            id
        }
    };
    let category = if starting.offbudget {
        None
    } else {
        starting_balance_category(db).await?
    };
    let columns = vec![
        ("acct", text(starting.account)),
        ("amount", int(starting.amount)),
        ("category", opt_text(category.as_deref())),
        ("description", text(payee)),
        ("date", int(starting.date)),
        ("cleared", flag(true)),
        ("reconciled", flag(false)),
        ("starting_balance_flag", flag(true)),
        ("sort_order", number(now.sort_order())),
        ("isParent", flag(false)),
        ("isChild", flag(false)),
    ];
    changes.push(insert("transactions", starting.id, columns));
    Ok(changes)
}

/// A starting balance for an account that exists, as a bank's first sync adds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewStartingBalance {
    pub id: String,
    pub account: String,
    pub date: Date,
    /// Minor units; a debt is negative.
    pub amount: i64,
}

/// Upstream's starting balance of a first bank sync (server/accounts/sync.ts). The account
/// must be live; whether it already has one is the caller's to check.
pub async fn add_starting_balance<C: ConnectionTrait>(
    db: &C,
    now: Now,
    new: &NewStartingBalance,
) -> Result<Vec<Change>, ChangeError> {
    ensure_id(&new.id)?;
    ensure_values(new.date, &[new.amount], &[])?;
    let account = live_account(db, &new.account).await?;
    let starting = Starting {
        id: &new.id,
        account: &new.account,
        offbudget: account.offbudget == Some(1),
        amount: new.amount,
        date: new.date.to_yyyymmdd(),
    };
    starting_rows(db, now, starting).await
}
