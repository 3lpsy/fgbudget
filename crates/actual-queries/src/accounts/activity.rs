use std::collections::HashMap;

use sea_orm::ConnectionTrait;

use crate::statement::statement;
use crate::{Date, QueryError};

/// What an account's live transactions say beyond its balance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AccountActivity {
    /// Live transactions not cleared yet, a split counted once.
    pub uncleared: i64,
    /// Of those, the ones an import brought: a bank's row it had not posted yet.
    pub pending: i64,
    /// The date of the newest live transaction.
    pub newest: Option<Date>,
}

const ACTIVITY: &str = "SELECT account, \
     COALESCE(SUM(CASE WHEN cleared = 1 THEN 0 ELSE 1 END), 0), MAX(date), \
     COALESCE(SUM(CASE WHEN cleared = 1 OR imported_id IS NULL THEN 0 ELSE 1 END), 0) \
     FROM v_transactions_internal_alive WHERE is_child = 0 AND account IS NOT NULL \
     GROUP BY account";

/// The activity of every account that has a live transaction, by account id.
pub async fn account_activity<C: ConnectionTrait>(
    db: &C,
) -> Result<HashMap<String, AccountActivity>, QueryError> {
    let mut found = HashMap::new();
    for row in db.query_all_raw(statement(ACTIVITY, Vec::new())).await? {
        let account: String = row.try_get_by_index(0)?;
        let newest: Option<i64> = row.try_get_by_index(2)?;
        let activity = AccountActivity {
            uncleared: row.try_get_by_index(1)?,
            pending: row.try_get_by_index(3)?,
            // A date no client writes reads as none rather than failing the list.
            newest: newest.and_then(|date| Date::from_yyyymmdd(date).ok()),
        };
        found.insert(account, activity);
    }
    Ok(found)
}
