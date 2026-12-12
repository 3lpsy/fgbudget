use fgbudget_actual_orm::transaction;
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::legs::Leg;
use super::transfer::{counterpart, is_categoryless, sync_transfer};
use crate::base::{
    ChangeError, Columns, Now, flag, insert, int, number, opt_text, text, transfer_account, update,
};

const TABLE: &str = "transactions";

/// A part about to be inserted, with what the split decided for it.
pub(super) struct NewLeg {
    pub leg: Leg,
    pub category: Option<String>,
    pub sort_order: f64,
}

pub(super) async fn new_part<C: ConnectionTrait>(
    db: &C,
    now: Now,
    parent: &transaction::Model,
    new: NewLeg,
    changes: &mut Vec<Change>,
    later: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    let NewLeg {
        leg,
        mut category,
        sort_order,
    } = new;
    let to = transfer_account(db, leg.payee.as_deref()).await?;
    let mut transfer = None;
    if let Some(to) = &to {
        if to == &leg.account {
            return Err(ChangeError::Invalid(
                "a transfer must go to another account",
            ));
        }
        if is_categoryless(db, &leg.account, to).await? {
            category = None;
        }
        transfer = Some(counterpart(db, now, &leg, to, None, later).await?);
    }
    let mut columns: Columns = vec![
        ("acct", text(leg.account.as_str())),
        ("amount", int(leg.amount)),
        ("date", int(leg.date)),
        ("cleared", flag(parent.cleared == Some(1))),
        ("reconciled", flag(parent.reconciled == Some(1))),
        (
            "starting_balance_flag",
            flag(parent.starting_balance_flag == Some(1)),
        ),
        ("sort_order", number(sort_order)),
        ("isParent", flag(false)),
        ("isChild", flag(true)),
        ("parent_id", text(parent.id.as_str())),
    ];
    let optional = [
        ("description", leg.payee.as_deref()),
        ("category", category.as_deref()),
        ("notes", leg.notes.as_deref()),
        ("transferred_id", transfer.as_deref()),
    ];
    for (column, value) in optional {
        if value.is_some() {
            columns.push((column, opt_text(value)));
        }
    }
    changes.push(insert(TABLE, &leg.id, columns));
    Ok(())
}

pub(super) async fn keep_part<C: ConnectionTrait>(
    db: &C,
    now: Now,
    row: &transaction::Model,
    parent: &transaction::Model,
    leg: Leg,
    category: Option<String>,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    let mut columns: Columns = Vec::new();
    if Some(leg.amount) != row.amount {
        columns.push(("amount", int(leg.amount)));
    }
    let texts = [
        ("description", &leg.payee, &row.description),
        ("category", &category, &row.category),
        ("notes", &leg.notes, &row.notes),
        ("acct", &parent.acct, &row.acct),
    ];
    for (column, new, old) in texts {
        if new != old {
            columns.push((column, opt_text(new.as_deref())));
        }
    }
    if parent.date != row.date {
        columns.push(("date", int(leg.date)));
    }
    if parent.cleared != row.cleared {
        columns.push(("cleared", flag(parent.cleared == Some(1))));
    }
    if columns.is_empty() {
        return Ok(());
    }
    changes.push(update(TABLE, &row.id, columns));
    let leg = Leg {
        transfer_id: row.transferred_id.clone(),
        ..leg
    };
    sync_transfer(db, now, &leg, changes).await
}
