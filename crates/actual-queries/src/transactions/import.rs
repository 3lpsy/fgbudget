use sea_orm::ConnectionTrait;

use super::Transaction;
use super::filter::ensure_id;
use super::row::{COLUMNS, PAYEE_JOIN, read_all};
use crate::{Date, QueryError};

/// How far from an incoming date a fuzzy match may be, both ways, inclusive.
pub const MATCH_WINDOW_DAYS: i64 = 7;
const MAX_IMPORTED_ID_CHARS: usize = 512;

/// The transaction of `account` an import with this id would match, or none. With
/// `include_deleted` a deleted one matches too, which is how upstream keeps a deleted
/// transaction from coming back when `sync-reimport-deleted` is off.
pub async fn by_imported_id<C: ConnectionTrait>(
    db: &C,
    account: &str,
    imported_id: &str,
    include_deleted: bool,
) -> Result<Option<Transaction>, QueryError> {
    ensure_id(account)?;
    if imported_id.is_empty() || imported_id.chars().count() > MAX_IMPORTED_ID_CHARS {
        return Err(QueryError::Invalid(
            "imported id must be 1 to 512 characters",
        ));
    }
    let view = if include_deleted {
        "v_transactions_internal"
    } else {
        "v_transactions"
    };
    let sql = format!(
        "SELECT {COLUMNS} FROM {view} t {PAYEE_JOIN} WHERE t.account = ? AND t.imported_id = ? \
         ORDER BY t.id LIMIT 1"
    );
    let values = vec![account.into(), imported_id.into()];
    Ok(read_all(db, &sql, values).await?.pop())
}

/// Live transactions of `account` an incoming one could fuzzily match: the same amount, within
/// `MATCH_WINDOW_DAYS` of `date`, nearest first, then by id where upstream leaves ties open.
/// With `incoming_imported_id`, those carrying a different imported id are left out.
pub async fn match_candidates<C: ConnectionTrait>(
    db: &C,
    account: &str,
    amount: i64,
    date: Date,
    incoming_imported_id: Option<&str>,
) -> Result<Vec<Transaction>, QueryError> {
    ensure_id(account)?;
    let from = date.add_days(-MATCH_WINDOW_DAYS)?;
    let to = date.add_days(MATCH_WINDOW_DAYS)?;
    let sql = format!(
        "SELECT {COLUMNS} FROM v_transactions t {PAYEE_JOIN} WHERE t.account = ? \
         AND t.amount = ? AND t.date >= ? AND t.date <= ? AND t.is_child = 0 \
         AND (t.imported_id IS NULL OR ? IS NULL)"
    );
    let values = vec![
        account.into(),
        amount.into(),
        from.to_yyyymmdd().into(),
        to.to_yyyymmdd().into(),
        incoming_imported_id.map(str::to_owned).into(),
    ];
    let mut found = read_all(db, &sql, values).await?;
    found.sort_by(|a, b| {
        let distance = |t: &Transaction| date.days_until(t.date).abs();
        distance(a).cmp(&distance(b)).then_with(|| a.id.cmp(&b.id))
    });
    Ok(found)
}
