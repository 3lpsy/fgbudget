use sea_orm::ConnectionTrait;

use super::filter::ensure_id;
use crate::statement::statement;
use crate::{Date, QueryError};

/// What a bank sync reads of an account to bring it to the bank's balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountStanding {
    /// What the cleared live transactions add up to, a split counted once.
    pub cleared: i64,
    /// The date of the oldest live transaction an import brought.
    pub oldest_imported: Option<Date>,
    /// Whether a live transaction is a starting balance: flagged as one, or paid to the
    /// "Starting Balance" payee by hand.
    pub has_starting_balance: bool,
}

const STANDING: &str = "SELECT \
     COALESCE(SUM(CASE WHEN cleared = 1 THEN amount ELSE 0 END), 0), \
     MIN(CASE WHEN imported_id IS NOT NULL THEN date END), \
     COALESCE(SUM(CASE WHEN starting_balance_flag = 1 OR payee IN \
     (SELECT id FROM payees WHERE LOWER(name) = 'starting balance' AND tombstone = 0) \
     THEN 1 ELSE 0 END), 0) \
     FROM v_transactions_internal_alive WHERE is_child = 0 AND account = ?";

/// The standing of one account, all zero and none for an account without transactions.
pub async fn account_standing<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<AccountStanding, QueryError> {
    ensure_id(account)?;
    let row = db
        .query_one_raw(statement(STANDING, vec![account.into()]))
        .await?;
    let Some(row) = row else {
        return Ok(AccountStanding {
            cleared: 0,
            oldest_imported: None,
            has_starting_balance: false,
        });
    };
    let oldest: Option<i64> = row.try_get_by_index(1)?;
    let starting: i64 = row.try_get_by_index(2)?;
    Ok(AccountStanding {
        cleared: row.try_get_by_index(0)?,
        oldest_imported: oldest.and_then(|date| Date::from_yyyymmdd(date).ok()),
        has_starting_balance: starting > 0,
    })
}
