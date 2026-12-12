use std::collections::HashMap;

use fgbudget_actual_math::Month;
use sea_orm::{ConnectionTrait, Value};

use crate::QueryError;
use crate::statement::statement;

/// How many transactions the list shows for one category.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CategoryUsage {
    /// In all.
    pub total: i64,
    /// Of those, the ones dated in the month asked about.
    pub in_month: i64,
}

// The list's category filter for every category at once: a part stands for its split, which
// counts once per category however many of its parts are in it, and is dated as the split is.
const USAGE: &str = "SELECT u.category, COUNT(*), \
     COALESCE(SUM(CASE WHEN t.date >= ? AND t.date <= ? THEN 1 ELSE 0 END), 0) \
     FROM (SELECT DISTINCT l.category AS category, \
           CASE WHEN l.is_child = 1 THEN l.parent_id ELSE l.id END AS listed \
           FROM v_transactions l WHERE l.is_parent = 0 AND l.category IS NOT NULL) u \
     JOIN v_transactions t ON t.id = u.listed AND t.is_child = 0 \
     GROUP BY u.category";

/// Per category that has any, how many transactions `transactions` lists for it, in all and
/// in `month`: through the category mapping, deleted rows and deleted categories left out.
pub async fn category_usage<C: ConnectionTrait>(
    db: &C,
    month: Month,
) -> Result<HashMap<String, CategoryUsage>, QueryError> {
    let first = i64::from(month.to_yyyymm()) * 100 + 1;
    let days: Vec<Value> = vec![first.into(), (first + 30).into()];
    let mut found = HashMap::new();
    for row in db.query_all_raw(statement(USAGE, days)).await? {
        let category: String = row.try_get_by_index(0)?;
        let usage = CategoryUsage {
            total: row.try_get_by_index(1)?,
            in_month: row.try_get_by_index(2)?,
        };
        found.insert(category, usage);
    }
    Ok(found)
}
