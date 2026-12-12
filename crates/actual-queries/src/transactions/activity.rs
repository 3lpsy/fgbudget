use std::collections::HashMap;

use sea_orm::{ConnectionTrait, Value};

use super::Transaction;
use crate::QueryError;
use crate::statement::statement;

// Both branches use raw primary or parent keys, while the view decides whether a part and
// its mapped category are visible. A split shows the newest assignment on a live part.
pub(super) const ACTIVITY: &str = "
 leaves(owner, id, category) AS (
   SELECT t.id, raw.id, raw.category FROM targets t
   CROSS JOIN transactions raw ON raw.id = t.id
   CROSS JOIN v_transactions v ON v.id = raw.id WHERE v.is_parent = 0 AND v.category IS NOT NULL
   UNION ALL
   SELECT t.id, raw.id, raw.category FROM targets t
   CROSS JOIN transactions raw ON raw.parent_id = t.id
   CROSS JOIN v_transactions v ON v.id = raw.id WHERE v.is_child = 1 AND v.category IS NOT NULL
 ),
 activity AS MATERIALIZED (
   SELECT l.owner, MAX((
     WITH cell AS MATERIALIZED (
       SELECT timestamp, value FROM messages_crdt WHERE dataset = 'transactions'
         AND row = l.id AND column = 'category'
     ), previous AS (
       SELECT MAX(timestamp) AS stamp FROM cell WHERE value <> 'S:' || l.category
     )
     SELECT MIN(c.timestamp) FROM cell c CROSS JOIN previous p
     WHERE c.value = 'S:' || l.category AND c.timestamp > p.stamp
   )) AS stamp FROM leaves l GROUP BY l.owner
 )";

/// The ordinary register reads history only for the rows on its returned page.
pub(super) async fn attach_activity<C: ConnectionTrait>(
    db: &C,
    rows: &mut [Transaction],
) -> Result<(), QueryError> {
    if rows.is_empty() {
        return Ok(());
    }
    let marks = vec!["(?)"; rows.len()].join(", ");
    let sql = format!(
        "WITH targets(id) AS (VALUES {marks}), {ACTIVITY} SELECT owner, substr(stamp, 1, 24) FROM activity"
    );
    let ids: Vec<Value> = rows.iter().map(|r| r.id.as_str().into()).collect();
    let mut stamps = HashMap::<String, Option<String>>::new();
    for row in db.query_all_raw(statement(sql, ids)).await? {
        stamps.insert(row.try_get_by_index(0)?, row.try_get_by_index(1)?);
    }
    for row in rows {
        row.categorized_at = stamps.remove(&row.id).flatten();
    }
    Ok(())
}
