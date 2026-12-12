use sea_orm::{ConnectionTrait, Value};

use super::filter::ensure_id;
use super::row::{COLUMNS, ORDER, PAYEE_JOIN, attach_parts, read_all};
use super::{Cursor, Transaction, TransactionFilter};
use crate::QueryError;
use crate::statement::statement;

/// The most rows one page of any list holds: the ceiling of the server's `api.max_page_size`.
pub const MAX_PAGE: u32 = 5000;

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// 1 to `MAX_PAGE`.
    pub limit: u32,
    /// The `next` of the page before, or none for the first page.
    pub after: Option<Cursor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransactionPage {
    /// Top-level transactions in the client's order, each split with its parts.
    pub transactions: Vec<Transaction>,
    /// Where the next page starts; none on the last page.
    pub next: Option<Cursor>,
}

// After the cursor in `ORDER`: date descending, flag ascending, sort_order descending, id.
// The leading bound on the date says nothing new; it lets SQLite seek the list index to the
// cursor, where the nested alternatives alone would have it walk from the newest row.
const AFTER: &str = "t.date <= ? AND (t.date < ? OR (t.date = ? \
     AND (IFNULL(t.starting_balance_flag, 0) > ? \
     OR (IFNULL(t.starting_balance_flag, 0) = ? AND (IFNULL(t.sort_order, 0) < ? \
     OR (IFNULL(t.sort_order, 0) = ? AND t.id > ?))))))";

/// One page of live transactions matching `filter`.
pub async fn transactions<C: ConnectionTrait>(
    db: &C,
    filter: &TransactionFilter,
    page: &Page,
) -> Result<TransactionPage, QueryError> {
    filter.validate()?;
    if page.limit == 0 || page.limit > MAX_PAGE {
        return Err(QueryError::Invalid("limit must be 1 to 5000"));
    }
    let (mut conditions, mut values) = filter.conditions();
    if let Some(after) = &page.after {
        let date: Value = after.date.to_yyyymmdd().into();
        let flag: Value = i64::from(after.starting_balance_flag).into();
        conditions.push(AFTER.to_owned());
        values.extend([date.clone(), date.clone(), date, flag.clone(), flag]);
        values.extend([after.sort_order.into(), after.sort_order.into()]);
        values.push(after.id.clone().into());
    }
    // One more than asked says whether there is a next page.
    values.push((i64::from(page.limit) + 1).into());
    let sql = format!(
        "SELECT {COLUMNS} FROM v_transactions t {PAYEE_JOIN} WHERE {} {ORDER} LIMIT ?",
        conditions.join(" AND ")
    );
    let mut found = read_all(db, &sql, values).await?;
    let limit = page.limit as usize;
    let next = if found.len() > limit {
        found.truncate(limit);
        found.last().map(|last| Cursor {
            date: last.date,
            starting_balance_flag: last.starting_balance_flag,
            sort_order: last.sort_order,
            id: last.id.clone(),
        })
    } else {
        None
    };
    attach_parts(db, &mut found).await?;
    Ok(TransactionPage {
        transactions: found,
        next,
    })
}

/// One live transaction, a split with its parts. A part is returned alone.
pub async fn transaction<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<Transaction>, QueryError> {
    ensure_id(id)?;
    let sql = format!("SELECT {COLUMNS} FROM v_transactions t {PAYEE_JOIN} WHERE t.id = ?");
    let mut found = read_all(db, &sql, vec![id.into()]).await?;
    attach_parts(db, &mut found).await?;
    super::activity::attach_activity(db, &mut found).await?;
    Ok(found.pop())
}

/// How many live transactions match `filter`, a split counted once: what every page of
/// `transactions` together would list.
pub async fn transaction_count<C: ConnectionTrait>(
    db: &C,
    filter: &TransactionFilter,
) -> Result<u64, QueryError> {
    filter.validate()?;
    let (conditions, values) = filter.conditions();
    let sql = format!(
        "SELECT COUNT(*) FROM v_transactions t {PAYEE_JOIN} WHERE {}",
        conditions.join(" AND ")
    );
    let row = db.query_one_raw(statement(sql, values)).await?;
    let count: i64 = match row {
        Some(row) => row.try_get_by_index(0)?,
        None => 0,
    };
    Ok(u64::try_from(count).unwrap_or(0))
}
