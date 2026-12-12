use std::collections::HashMap;

use sea_orm::ConnectionTrait;

use crate::statement::statement;
use crate::{Date, QueryError};

const LAST_USED: &str = "SELECT payee, MAX(date) FROM v_transactions_internal_alive \
     WHERE payee IS NOT NULL GROUP BY payee";

/// The date of the newest live transaction of each payee that has one, through
/// `payee_mapping`, parts included: the same rows `Payee::usage` counts.
pub async fn payee_last_used<C: ConnectionTrait>(
    db: &C,
) -> Result<HashMap<String, Date>, QueryError> {
    let mut found = HashMap::new();
    for row in db.query_all_raw(statement(LAST_USED, Vec::new())).await? {
        let payee: String = row.try_get_by_index(0)?;
        let newest: Option<i64> = row.try_get_by_index(1)?;
        if let Some(date) = newest.and_then(|date| Date::from_yyyymmdd(date).ok()) {
            found.insert(payee, date);
        }
    }
    Ok(found)
}
