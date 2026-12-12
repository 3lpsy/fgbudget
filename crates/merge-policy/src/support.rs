//! Rows for this crate's tests: an invented account, a bank's row and a person's.

use fgbudget_changes::StoredTransaction;

use crate::Leg;

pub(crate) fn row(id: &str, amount: i64, date: i64) -> StoredTransaction {
    StoredTransaction {
        id: id.to_owned(),
        account: Some("checking".to_owned()),
        date: Some(date),
        amount,
        sort_order: Some(1.0),
        ..StoredTransaction::default()
    }
}

/// A row a bank reported: booked, with its id and its own spelling of the payee.
pub(crate) fn bank(id: &str, amount: i64, date: i64) -> StoredTransaction {
    StoredTransaction {
        cleared: true,
        imported_id: Some(format!("bank-{id}")),
        imported_payee: Some("LANTERN CAFE 0042".to_owned()),
        raw_synced_data: Some("{}".to_owned()),
        ..row(id, amount, date)
    }
}

/// A row a person entered, with their payee, category and notes.
pub(crate) fn entered(id: &str, amount: i64, date: i64) -> StoredTransaction {
    StoredTransaction {
        payee: Some("payee-cafe".to_owned()),
        category: Some("cat-dining".to_owned()),
        notes: Some("with Ada".to_owned()),
        ..row(id, amount, date)
    }
}

pub(crate) fn leg(row: StoredTransaction) -> Leg {
    Leg {
        row,
        ..Leg::default()
    }
}

/// A transfer out of checking into `to`, as its checking half with the other half attached.
pub(crate) fn transfer(id: &str, amount: i64, date: i64, to: &str) -> Leg {
    let half = StoredTransaction {
        account: Some(to.to_owned()),
        payee: Some("payee-of-checking".to_owned()),
        transfer_id: Some(id.to_owned()),
        ..row(&format!("{id}-half"), -amount, date)
    };
    Leg {
        row: StoredTransaction {
            payee: Some(format!("payee-of-{to}")),
            transfer_id: Some(half.id.clone()),
            ..row(id, amount, date)
        },
        parts: Vec::new(),
        other_half: Some(half),
    }
}

/// A split of `whole` into parts of the given amounts.
pub(crate) fn split(whole: StoredTransaction, amounts: &[i64]) -> Leg {
    let parts = amounts
        .iter()
        .enumerate()
        .map(|(index, amount)| StoredTransaction {
            id: format!("{}-part-{index}", whole.id),
            amount: *amount,
            category: Some(format!("cat-{index}")),
            payee: whole.payee.clone(),
            is_child: true,
            parent_id: Some(whole.id.clone()),
            sort_order: Some(-(index as f64)),
            date: whole.date,
            account: whole.account.clone(),
            ..StoredTransaction::default()
        });
    Leg {
        parts: parts.collect(),
        row: StoredTransaction {
            is_parent: true,
            category: None,
            ..whole
        },
        other_half: None,
    }
}
