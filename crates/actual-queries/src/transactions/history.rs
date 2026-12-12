use sea_orm::ConnectionTrait;

use super::filter::ensure_id;
use crate::QueryError;
use crate::statement::statement;

/// The most rows either history query returns.
pub const MAX_HISTORY: u64 = 200;

fn ensure_limit(limit: u64) -> Result<(), QueryError> {
    if (1..=MAX_HISTORY).contains(&limit) {
        Ok(())
    } else {
        Err(QueryError::Invalid("history limit must be 1 to 200"))
    }
}

/// The categories a payee's last categorized transactions carry, newest first, parts of
/// splits included: what a person chose for this payee before.
pub async fn payee_category_history<C: ConnectionTrait>(
    db: &C,
    payee: &str,
    limit: u64,
) -> Result<Vec<String>, QueryError> {
    ensure_id(payee)?;
    ensure_limit(limit)?;
    // The inner select finds the payee's rows by index; the view alone would read every row.
    let sql = "SELECT t.category FROM v_transactions t WHERE t.payee = ? \
         AND t.id IN (SELECT x.id FROM transactions x \
         JOIN payee_mapping m ON m.id = x.description WHERE m.targetId = ?) \
         AND t.category IS NOT NULL AND t.is_parent = 0 \
         ORDER BY t.date DESC, t.id LIMIT ?";
    let rows = db
        .query_all_raw(statement(
            sql,
            vec![payee.into(), payee.into(), (limit as i64).into()],
        ))
        .await?;
    rows.iter()
        .map(|row| Ok(row.try_get_by_index(0)?))
        .collect()
}

/// Payee names with the category each was last filed under, most recently used first: the
/// examples a categorizer is shown. One row per payee and category.
pub async fn categorized_examples<C: ConnectionTrait>(
    db: &C,
    limit: u64,
) -> Result<Vec<(String, String)>, QueryError> {
    ensure_limit(limit)?;
    let sql = "SELECT p.name, t.category, MAX(t.date) AS last FROM v_transactions t \
         JOIN payees p ON p.id = t.payee \
         WHERE t.category IS NOT NULL AND t.is_parent = 0 AND p.name IS NOT NULL AND p.name != '' \
         GROUP BY t.payee, t.category ORDER BY last DESC, p.name, t.category LIMIT ?";
    let rows = db
        .query_all_raw(statement(sql, vec![(limit as i64).into()]))
        .await?;
    rows.iter()
        .map(|row| Ok((row.try_get_by_index(0)?, row.try_get_by_index(1)?)))
        .collect()
}
