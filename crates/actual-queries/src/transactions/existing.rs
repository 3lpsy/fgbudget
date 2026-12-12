use sea_orm::{ConnectionTrait, QueryResult};

use super::filter::ensure_id;
use crate::statement::statement;
use crate::{Date, QueryError};

/// A transaction of one account as import matching reads it: `v_transactions`' columns, plus
/// the raw synced data and whether the row is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    pub id: String,
    pub is_parent: bool,
    pub is_child: bool,
    pub parent_id: Option<String>,
    pub category: Option<String>,
    pub amount: i64,
    pub payee: Option<String>,
    pub notes: Option<String>,
    pub date: Date,
    pub imported_id: Option<String>,
    pub imported_payee: Option<String>,
    pub cleared: bool,
    pub reconciled: bool,
    pub tombstone: bool,
    pub raw_synced_data: Option<String>,
    pub starting_balance: bool,
    pub transfer_id: Option<String>,
    pub schedule: Option<String>,
}

const COLUMNS: &str = "t.id, t.is_parent, t.is_child, t.parent_id, t.category, t.amount, \
     t.payee, t.notes, t.date, t.imported_id, t.imported_payee, t.cleared, t.reconciled, \
     t.tombstone, t.raw_synced_data, t.starting_balance_flag, t.transfer_id, t.schedule";
// The view's own order, which upstream's fuzzy matching depends on.
const ORDER: &str = "ORDER BY t.date DESC, IFNULL(t.starting_balance_flag, 0), \
     IFNULL(t.sort_order, 0) DESC, t.id";

impl ImportRow {
    fn read(row: &QueryResult) -> Result<Self, QueryError> {
        let flag = |index: usize| -> Result<bool, QueryError> {
            Ok(row.try_get_by_index::<Option<i64>>(index)? == Some(1))
        };
        Ok(Self {
            id: row.try_get_by_index(0)?,
            is_parent: flag(1)?,
            is_child: flag(2)?,
            parent_id: row.try_get_by_index(3)?,
            category: row.try_get_by_index(4)?,
            amount: row.try_get_by_index::<Option<i64>>(5)?.unwrap_or_default(),
            payee: row.try_get_by_index(6)?,
            notes: row.try_get_by_index(7)?,
            date: Date::from_stored(row.try_get_by_index(8)?),
            imported_id: row.try_get_by_index(9)?,
            imported_payee: row.try_get_by_index(10)?,
            cleared: flag(11)?,
            reconciled: flag(12)?,
            tombstone: flag(13)?,
            raw_synced_data: row.try_get_by_index(14)?,
            starting_balance: flag(15)?,
            transfer_id: row.try_get_by_index(16)?,
            schedule: row.try_get_by_index(17)?,
        })
    }
}

/// Everything an import into `account` is matched against (`docs/internal/PROTOCOL.md`
/// section 13): the live transactions as `v_transactions` lists them, in its order, then the
/// deleted ones, which only an imported id may match.
pub async fn import_rows<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<Vec<ImportRow>, QueryError> {
    ensure_id(account)?;
    let live = format!(
        "SELECT {COLUMNS} FROM v_transactions t WHERE t.account = ? AND t.date IS NOT NULL {ORDER}"
    );
    let deleted = format!(
        "SELECT {COLUMNS} FROM v_transactions_internal t WHERE t.account = ? \
         AND t.tombstone = 1 AND t.date IS NOT NULL {ORDER}"
    );
    let mut found = Vec::new();
    for sql in [live, deleted] {
        let rows = db
            .query_all_raw(statement(sql, vec![account.into()]))
            .await?;
        for row in &rows {
            found.push(ImportRow::read(row)?);
        }
    }
    Ok(found)
}
