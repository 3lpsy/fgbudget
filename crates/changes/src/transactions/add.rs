use std::collections::HashSet;

use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::legs::Leg;
use super::new::{NewTransaction, TRANSACTION_SORT_INCREMENT};
use super::transfer::{counterpart, is_categoryless};
use crate::base::{
    ChangeError, Columns, Now, flag, insert, int, live_account, live_category, live_payee, number,
    opt_text, text, transfer_account,
};

const TABLE: &str = "transactions";
const MAX_BATCH: usize = 1000;

/// Adds transactions as upstream's API `addTransactions` does, the first sorted at `now` and
/// each next one `TRANSACTION_SORT_INCREMENT` lower. Rows: one per transaction and part, and
/// for each one paid to a transfer payee, the other half in the other account.
pub async fn add_transactions<C: ConnectionTrait>(
    db: &C,
    now: Now,
    transactions: &[NewTransaction],
) -> Result<Vec<Change>, ChangeError> {
    if transactions.is_empty() || transactions.len() > MAX_BATCH {
        return Err(ChangeError::Invalid("add 1 to 1000 transactions at a time"));
    }
    let mut ids = HashSet::new();
    let all_ids = transactions
        .iter()
        .flat_map(|t| std::iter::once(&t.id).chain(t.parts.iter().map(|p| &p.id)));
    for id in all_ids {
        if !ids.insert(id.as_str()) {
            return Err(ChangeError::Invalid(
                "every transaction and part needs its own id",
            ));
        }
    }
    let mut changes = Vec::new();
    for (index, transaction) in transactions.iter().enumerate() {
        let sort_order = now.sort_order() - index as f64 * TRANSACTION_SORT_INCREMENT;
        insert_transaction(db, now, sort_order, transaction, false, &mut changes).await?;
    }
    Ok(changes)
}

/// One transaction with its parts and transfers. Upstream's `batchUpdateTransactions` for one
/// added row, then `onInsert` for every row that is not a split parent.
pub(crate) async fn insert_transaction<C: ConnectionTrait>(
    db: &C,
    now: Now,
    sort_order: f64,
    t: &NewTransaction,
    starting_balance: bool,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    t.validate()?;
    let account = live_account(db, &t.account).await?;
    let offbudget = account.offbudget == Some(1);
    if let Some(payee) = &t.payee {
        live_payee(db, payee).await?;
    }
    if let Some(id) = &t.schedule {
        fgbudget_actual_queries::stored_schedule(db, id)
            .await?
            .ok_or(ChangeError::NotFound("schedule"))?;
    }
    let is_parent = !t.parts.is_empty();
    let category = if is_parent || offbudget {
        None
    } else {
        known_category(db, t.category.as_deref()).await?
    };
    let leg = Leg {
        id: t.id.clone(),
        account: t.account.clone(),
        amount: t.amount,
        date: t.date.to_yyyymmdd(),
        payee: t.payee.clone(),
        notes: t.notes.clone(),
        schedule: t.schedule.clone(),
        transfer_id: None,
    };
    let row = Row {
        cleared: t.cleared,
        starting_balance,
        sort_order,
        category,
        imported_peer_category: t
            .category
            .as_deref()
            .filter(|_| offbudget && t.imported_id.is_some()),
        is_parent,
        parent: None,
        imported_id: t.imported_id.as_deref(),
        imported_payee: t.imported_payee.as_deref(),
    };
    let mut later = Vec::new();
    insert_leg(db, now, &leg, row.clone(), changes, &mut later).await?;
    for (index, part) in t.parts.iter().enumerate() {
        let payee = part.payee.clone().or_else(|| t.payee.clone());
        if let Some(payee) = &payee {
            live_payee(db, payee).await?;
        }
        let category = if offbudget {
            None
        } else {
            known_category(db, part.category.as_deref()).await?
        };
        let leg = Leg {
            id: part.id.clone(),
            amount: part.amount,
            payee,
            notes: part.notes.clone(),
            schedule: None,
            ..leg.clone()
        };
        let row = Row {
            category,
            imported_peer_category: part
                .category
                .as_deref()
                .filter(|_| offbudget && t.imported_id.is_some()),
            is_parent: false,
            parent: Some(t.id.as_str()),
            sort_order: 0.0 - index as f64,
            imported_id: None,
            imported_payee: None,
            ..row.clone()
        };
        insert_leg(db, now, &leg, row, changes, &mut later).await?;
    }
    // The other halves follow the rows they point at.
    changes.extend(later);
    Ok(())
}

#[derive(Clone)]
struct Row<'a> {
    cleared: bool,
    starting_balance: bool,
    sort_order: f64,
    category: Option<String>,
    imported_peer_category: Option<&'a str>,
    is_parent: bool,
    parent: Option<&'a str>,
    imported_id: Option<&'a str>,
    imported_payee: Option<&'a str>,
}

async fn known_category<C: ConnectionTrait>(
    db: &C,
    category: Option<&str>,
) -> Result<Option<String>, ChangeError> {
    match category {
        Some(id) => Ok(Some(live_category(db, id).await?.id)),
        None => Ok(None),
    }
}

async fn insert_leg<C: ConnectionTrait>(
    db: &C,
    now: Now,
    leg: &Leg,
    row: Row<'_>,
    changes: &mut Vec<Change>,
    later: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    let to = if row.is_parent {
        None
    } else {
        transfer_account(db, leg.payee.as_deref()).await?
    };
    let mut category = row.category;
    let mut transfer = None;
    if let Some(to) = &to {
        if to == &leg.account {
            return Err(ChangeError::Invalid(
                "a transfer must go to another account",
            ));
        }
        let peer_category = if is_categoryless(db, &leg.account, to).await? {
            category = None;
            None
        } else {
            known_category(db, row.imported_peer_category).await?
        };
        transfer = Some(counterpart(db, now, leg, to, peer_category.as_deref(), later).await?);
    }
    let mut columns: Columns = vec![
        ("acct", text(leg.account.as_str())),
        ("amount", int(leg.amount)),
        ("date", int(leg.date)),
        ("cleared", flag(row.cleared)),
        ("reconciled", flag(false)),
        ("sort_order", number(row.sort_order)),
        ("isParent", flag(row.is_parent)),
        ("isChild", flag(row.parent.is_some())),
        ("starting_balance_flag", flag(row.starting_balance)),
    ];
    let optional = [
        ("description", leg.payee.as_deref()),
        ("schedule", leg.schedule.as_deref()),
        ("category", category.as_deref()),
        ("notes", leg.notes.as_deref()),
        ("parent_id", row.parent),
        ("financial_id", row.imported_id),
        ("imported_description", row.imported_payee),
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
