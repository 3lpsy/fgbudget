use sea_orm::{ConnectionTrait, Value};

use crate::QueryError;
use crate::statement::statement;
use crate::transactions::{MAX_PAGE, ensure_id};

pub struct SeriesNames {
    pub payee: Option<String>,
    pub account: Option<String>,
}

/// The live payee and account names of each series, in the same order as its ids.
pub async fn series_names<C: ConnectionTrait>(
    db: &C,
    pairs: &[(&str, &str)],
) -> Result<Vec<SeriesNames>, QueryError> {
    if pairs.is_empty() {
        return Ok(Vec::new());
    }
    if pairs.len() > MAX_PAGE as usize {
        return Err(QueryError::Invalid("at most 5000 series at a time"));
    }
    let mut values: Vec<Value> = Vec::with_capacity(pairs.len() * 3);
    for (position, &(payee, account)) in pairs.iter().enumerate() {
        ensure_id(payee)?;
        ensure_id(account)?;
        values.extend([Value::from(position as i64), payee.into(), account.into()]);
    }
    let slots = vec!["(?, ?, ?)"; pairs.len()].join(", ");
    let sql = format!(
        "WITH requested(position, payee, account) AS (VALUES {slots}) \
         SELECT p.name, CASE WHEN a.id IS NOT NULL THEN COALESCE(a.name, '') END \
         FROM requested s \
         LEFT JOIN v_payees p ON p.id = s.payee AND p.tombstone = 0 \
         LEFT JOIN accounts a ON a.id = s.account AND a.tombstone = 0 \
         ORDER BY s.position"
    );
    let rows = db.query_all_raw(statement(sql, values)).await?;
    rows.into_iter()
        .map(|row| {
            let name: Option<String> = row.try_get_by_index(0)?;
            Ok(SeriesNames {
                payee: name.filter(|name| !name.trim().is_empty()),
                account: row.try_get_by_index(1)?,
            })
        })
        .collect()
}
