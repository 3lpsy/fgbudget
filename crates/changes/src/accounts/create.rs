use fgbudget_actual_orm::account::{Column, Entity};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use super::starting::{Starting, starting_rows};
use crate::base::{
    ChangeError, Now, ensure_amount, ensure_id, ensure_name, flag, insert, new_id, number, text,
};
use crate::sort::{Ordered, shove};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAccount {
    pub id: String,
    pub name: String,
    pub offbudget: bool,
    /// Minor units; non-zero adds the starting balance transaction.
    pub balance: i64,
}

/// Upstream's `createAccount`. Rows: the account after the last of its kind (on or off
/// budget, deleted ones counted), its transfer payee and that payee's mapping; with a
/// balance, the "Starting Balance" payee if there is none and a cleared transaction dated
/// today in the income category "Starting Balances" (none off budget).
pub async fn create_account<C: ConnectionTrait>(
    db: &C,
    now: Now,
    account: &NewAccount,
) -> Result<Vec<Change>, ChangeError> {
    ensure_id(&account.id)?;
    ensure_name(&account.name)?;
    ensure_amount(account.balance)?;
    let kind = i64::from(account.offbudget);
    let rows = Entity::find()
        .filter(Column::Offbudget.eq(kind))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    let ordered: Vec<Ordered> = rows
        .into_iter()
        .map(|row| Ordered {
            id: row.id,
            sort_order: row.sort_order.unwrap_or_default(),
        })
        .collect();
    let place = shove(&ordered, None);
    let mut changes = vec![insert(
        "accounts",
        &account.id,
        vec![
            ("name", text(account.name.as_str())),
            ("offbudget", flag(account.offbudget)),
            ("closed", flag(false)),
            ("sort_order", number(place.sort_order)),
        ],
    )];
    let payee = new_id();
    let transfer = vec![
        ("name", text("")),
        ("transfer_acct", text(account.id.as_str())),
    ];
    changes.push(insert("payees", &payee, transfer));
    changes.push(insert(
        "payee_mapping",
        &payee,
        vec![("targetId", text(payee.as_str()))],
    ));
    if account.balance == 0 {
        return Ok(changes);
    }
    let id = new_id();
    let date = now.today.to_yyyymmdd();
    let balance = Starting {
        id: &id,
        account: &account.id,
        offbudget: account.offbudget,
        amount: account.balance,
        date,
    };
    changes.extend(starting_rows(db, now, balance).await?);
    Ok(changes)
}
