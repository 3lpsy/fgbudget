use std::collections::HashMap;

use sea_orm::ConnectionTrait;

use super::list::{Account, accounts};
use crate::QueryError;
use crate::statement::statement;

/// An account with what its transactions add up to.
#[derive(Debug, Clone, PartialEq)]
pub struct AccountBalance {
    pub account: Account,
    pub cleared: i64,
    pub uncleared: i64,
}

impl AccountBalance {
    /// The balance the sidebar shows.
    pub fn total(&self) -> i64 {
        self.cleared.saturating_add(self.uncleared)
    }
}

// The app's balance bindings: live transactions with a split counted once, through its parent.
const BALANCES: &str = "SELECT account, \
     COALESCE(SUM(CASE WHEN cleared = 1 THEN amount ELSE 0 END), 0), \
     COALESCE(SUM(CASE WHEN cleared = 1 THEN 0 ELSE amount END), 0) \
     FROM v_transactions_internal_alive WHERE is_child = 0 GROUP BY account";

/// Every live account with its cleared and uncleared balance, in the client's order. On and
/// off budget, open and closed: the caller groups them.
pub async fn account_balances<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<AccountBalance>, QueryError> {
    let mut sums: HashMap<String, (i64, i64)> = HashMap::new();
    for row in db.query_all_raw(statement(BALANCES, Vec::new())).await? {
        let account: String = row.try_get_by_index(0)?;
        sums.insert(
            account,
            (row.try_get_by_index(1)?, row.try_get_by_index(2)?),
        );
    }
    let balances = accounts(db).await?.into_iter().map(|account| {
        let (cleared, uncleared) = sums.get(&account.id).copied().unwrap_or_default();
        AccountBalance {
            account,
            cleared,
            uncleared,
        }
    });
    Ok(balances.collect())
}
