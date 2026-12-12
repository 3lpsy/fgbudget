use std::collections::{HashMap, HashSet};

use fgbudget_actual_queries::{
    MAX_PAGE, Page, QueryError as ReadError, Transaction, transaction, transaction_count,
    transactions, transactions_by_ids,
};
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_orm::DbConnection;
use fgbudget_wire::{BulkActionData, BulkSkipReason, TransactionBulkData, TransactionQuery};
use fgbudget_wire_meta::ApiError;

use crate::transactions::list::filter_of;

/// One transaction a bulk request names: its id as sent, and the row when the budget has it.
pub struct Target {
    pub id: String,
    pub row: Option<Transaction>,
}

impl Target {
    /// The row while any action may touch it, or why none may: it is gone, a part of a
    /// split, reconciled, or in a closed account.
    pub fn open_row(&self, lookup: &Lookup) -> Result<&Transaction, BulkSkipReason> {
        let row = self.row.as_ref().ok_or(BulkSkipReason::NotFound)?;
        if row.is_child {
            return Err(BulkSkipReason::Part);
        }
        if row.reconciled {
            return Err(BulkSkipReason::Reconciled);
        }
        let account = row
            .account
            .as_deref()
            .and_then(|id| lookup.accounts.get(id));
        if account.is_some_and(|account| account.closed) {
            return Err(BulkSkipReason::ClosedAccount);
        }
        Ok(row)
    }
}

/// Whether a row is one side of a transfer: its payee and category are the transfer's.
pub(super) fn is_transfer(row: &Transaction) -> bool {
    row.transfer_id.is_some() || row.transfer_account.is_some()
}

/// Every transaction a filter matches, or 409 with the count when that is more than `cap`.
async fn matching(
    live: &DbConnection,
    query: &TransactionQuery,
    search_amount: Option<i64>,
    cap: u32,
) -> Result<Vec<Target>, ApiError> {
    let filter = filter_of(query, search_amount)?;
    let count = transaction_count(live, &filter).await;
    let count = count.map_err(read_error)?;
    if count > u64::from(cap) {
        return Err(ApiError::conflict(format!(
            "{count} transactions match this filter; a bulk action takes at most {cap}"
        )));
    }
    let mut page = Page {
        limit: MAX_PAGE,
        after: None,
    };
    let mut found = Vec::new();
    loop {
        let listed = transactions(live, &filter, &page).await;
        let listed = listed.map_err(read_error)?;
        found.extend(listed.transactions.into_iter().map(|row| Target {
            id: row.id.clone(),
            row: Some(row),
        }));
        match listed.next {
            Some(next) => page.after = Some(next),
            None => return Ok(found),
        }
    }
}

/// The transactions a request acts on, each once and in the order sent: its `ids`, the rows
/// of a restore, or what its filter matches. More than `cap` is refused, not cut short.
pub(super) async fn targets(
    live: &DbConnection,
    data: &TransactionBulkData,
    search_amount: Option<i64>,
    cap: u32,
) -> Result<Vec<Target>, ApiError> {
    if let Some(query) = &data.filter {
        return matching(live, query, search_amount, cap).await;
    }
    let named: Vec<&str> = match &data.action {
        BulkActionData::Restore { rows } => rows.iter().map(|row| row.id.as_str()).collect(),
        _ => data.ids.iter().map(String::as_str).collect(),
    };
    let mut seen = HashSet::new();
    let named: Vec<&str> = named.into_iter().filter(|id| seen.insert(*id)).collect();
    if named.len() > cap as usize {
        return Err(ApiError::invalid(format!(
            "A bulk action takes at most {cap} transactions"
        )));
    }
    let ids: Vec<String> = named.iter().map(|id| (*id).to_owned()).collect();
    let rows = match transactions_by_ids(live, &ids).await {
        Ok(rows) => rows,
        // An id no budget row can have refuses the one read: each is then read alone.
        Err(ReadError::Invalid(_)) => return one_by_one(live, ids).await,
        Err(error) => return Err(read_error(error)),
    };
    let mut rows: HashMap<String, Transaction> =
        rows.into_iter().map(|row| (row.id.clone(), row)).collect();
    let found = ids.into_iter().map(|id| Target {
        row: rows.remove(&id),
        id,
    });
    Ok(found.collect())
}

async fn one_by_one(live: &DbConnection, ids: Vec<String>) -> Result<Vec<Target>, ApiError> {
    let mut found = Vec::with_capacity(ids.len());
    for id in ids {
        let row = match transaction(live, &id).await {
            Ok(row) => row,
            // An id no budget row can have names nothing.
            Err(ReadError::Invalid(_)) => None,
            Err(error) => return Err(read_error(error)),
        };
        found.push(Target { id, row });
    }
    Ok(found)
}
