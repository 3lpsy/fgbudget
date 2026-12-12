use chrono::{DateTime, Utc};
use fgbudget_orm::distinct_transaction::{self, Column, Entity};
use sea_orm::{
    ActiveModelTrait, ActiveValue::NotSet, ActiveValue::Set, ColumnTrait, Condition,
    ConnectionTrait, EntityTrait, QueryFilter, QuerySelect,
};

use crate::QueryError;
use crate::validate::{ensure, is_id, is_label};

/// The most pairs one read returns.
pub const MAX_DISTINCT_PAIRS: u64 = 20_000;
const MAX_REF_CHARS: usize = 128;

fn ordered<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Remembers that two transactions are not the same purchase. Saying it twice is fine.
pub async fn remember_distinct<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    a: &str,
    b: &str,
    reason: &'static str,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let is_pair = a != b && is_label(a, MAX_REF_CHARS) && is_label(b, MAX_REF_CHARS);
    ensure(is_pair, "a pair is two transaction ids")?;
    let (low, high) = ordered(a, b);
    let row = distinct_transaction::ActiveModel {
        id: NotSet,
        file_id: Set(file_id.to_owned()),
        low_id: Set(low.to_owned()),
        high_id: Set(high.to_owned()),
        reason: Set(reason.to_owned()),
        created_at: Set(now),
    };
    match row.insert(db).await.map_err(QueryError::from) {
        Ok(_) | Err(QueryError::Exists) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Forgets a pair: a person merged the two after all.
pub async fn forget_distinct<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    a: &str,
    b: &str,
) -> Result<(), QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let (low, high) = ordered(a, b);
    Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::LowId.eq(low))
        .filter(Column::HighId.eq(high))
        .exec(db)
        .await?;
    Ok(())
}

/// Every pair of a file, each as `(low, high)`.
pub async fn list_distinct<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<(String, String)>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let rows = Entity::find()
        .filter(Column::FileId.eq(file_id))
        .limit(MAX_DISTINCT_PAIRS)
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.low_id, row.high_id))
        .collect())
}

/// Deletes the pairs that name any of these transactions, which are gone from the budget.
pub async fn delete_distinct_of<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    gone: &[String],
) -> Result<u64, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    if gone.is_empty() {
        return Ok(0);
    }
    let ids = || gone.iter().map(String::as_str);
    let deleted = Entity::delete_many()
        .filter(Column::FileId.eq(file_id))
        .filter(
            Condition::any()
                .add(Column::LowId.is_in(ids()))
                .add(Column::HighId.is_in(ids())),
        )
        .exec(db)
        .await?;
    Ok(deleted.rows_affected)
}
