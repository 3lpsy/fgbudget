use sea_orm::{ConnectionTrait, QueryResult};

use crate::QueryError;
use crate::statement::statement;
use crate::transactions::ensure_id;

/// A live schedule with the rule that drives it and its next date, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSchedule {
    pub id: String,
    pub name: Option<String>,
    pub is_completed: bool,
    pub posts_transaction: bool,
    pub rule_id: String,
    pub conditions_op: Option<String>,
    /// The rule's conditions, JSON text.
    pub conditions: String,
    /// The next date as `20261117`.
    pub next_date: Option<i64>,
}

// The next date as upstream's `v_schedules` reads it: the local one while its stamp is the
// base's, else the base one another client moved.
const SELECT: &str = "SELECT s.id, s.name, s.completed, s.posts_transaction, r.id, \
     r.conditions, CASE WHEN n.local_next_date_ts = n.base_next_date_ts \
     THEN n.local_next_date ELSE n.base_next_date END, r.conditions_op FROM schedules s \
     JOIN rules r ON r.id = s.rule AND r.tombstone = 0 \
     LEFT JOIN schedules_next_date n ON n.schedule_id = s.id AND IFNULL(n.tombstone, 0) = 0 \
     WHERE s.tombstone = 0";

fn read(row: &QueryResult) -> Result<StoredSchedule, QueryError> {
    let flag = |index: usize| -> Result<bool, QueryError> {
        Ok(row.try_get_by_index::<Option<i64>>(index)? == Some(1))
    };
    Ok(StoredSchedule {
        id: row.try_get_by_index(0)?,
        name: row.try_get_by_index(1)?,
        is_completed: flag(2)?,
        posts_transaction: flag(3)?,
        rule_id: row.try_get_by_index(4)?,
        conditions: row
            .try_get_by_index::<Option<String>>(5)?
            .unwrap_or_else(|| "[]".to_owned()),
        next_date: row.try_get_by_index(6)?,
        conditions_op: row.try_get_by_index(7)?,
    })
}

/// Every live schedule whose rule is live, by id, in one statement. A budget holds few.
pub async fn stored_schedules<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<StoredSchedule>, QueryError> {
    let sql = format!("{SELECT} ORDER BY s.id");
    let rows = db.query_all_raw(statement(sql, Vec::new())).await?;
    rows.iter().map(read).collect()
}

/// One live schedule, or none.
pub async fn stored_schedule<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<StoredSchedule>, QueryError> {
    ensure_id(id)?;
    let sql = format!("{SELECT} AND s.id = ?");
    let row = db.query_one_raw(statement(sql, vec![id.into()])).await?;
    row.as_ref().map(read).transpose()
}
