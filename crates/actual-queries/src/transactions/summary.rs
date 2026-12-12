use sea_orm::{ConnectionTrait, Value};

use super::TransactionFilter;
use super::filter::{IN_GROUP, PART_IDS, UNCATEGORIZED};
use crate::QueryError;
use crate::statement::statement;

/// What a filter lists in all, without reading the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TransactionSummary {
    /// The transactions `transactions` would list over every page.
    pub count: i64,
    /// The signed sum of their rows; see `transaction_summary`.
    pub amount: i64,
}

/// How many transactions `filter` lists and what they add up to. With a category, a group, a
/// payee or uncategorized in the filter only the rows in it are added (a plain transaction, or
/// those parts of a split; with several, a row must be in each), so a split adds what
/// matches, not its whole.
pub async fn transaction_summary<C: ConnectionTrait>(
    db: &C,
    filter: &TransactionFilter,
) -> Result<TransactionSummary, QueryError> {
    filter.validate()?;
    let (conditions, values) = filter.conditions();
    let listed = conditions.join(" AND ");
    let in_group = format!("r.category IN {IN_GROUP}");
    let open_part = format!("r.id IN ({PART_IDS}{UNCATEGORIZED})");
    let mut rows = Vec::new();
    let mut bound: Vec<Value> = Vec::new();
    if let Some(category) = &filter.category {
        rows.push("r.category = ?");
        bound.push(category.clone().into());
    }
    if let Some(group) = &filter.category_group {
        rows.push(&in_group);
        bound.push(group.clone().into());
    }
    if let Some(payee) = &filter.payee {
        rows.push("r.payee = ?");
        bound.push(payee.clone().into());
    }
    if filter.uncategorized {
        rows.push(&open_part);
    }
    // Only splits need a second lookup. The stored parent_id is indexed; the view still
    // decides which children are live and how their categories and payees are mapped.
    let amount = if rows.is_empty() {
        "t.amount".to_owned()
    } else {
        format!(
            "CASE WHEN t.is_parent = 0 THEN t.amount ELSE (SELECT SUM(r.amount) \
             FROM transactions child JOIN v_transactions r ON r.id = child.id \
             WHERE child.parent_id = t.id AND r.is_child = 1 AND r.is_parent = 0 AND {}) END",
            rows.join(" AND ")
        )
    };
    let sql =
        format!("SELECT COUNT(*), COALESCE(SUM({amount}), 0) FROM v_transactions t WHERE {listed}");
    bound.extend(values);
    let Some(row) = db.query_one_raw(statement(sql, bound)).await? else {
        return Ok(TransactionSummary::default());
    };
    Ok(TransactionSummary {
        count: row.try_get_by_index(0)?,
        amount: row.try_get_by_index(1)?,
    })
}
