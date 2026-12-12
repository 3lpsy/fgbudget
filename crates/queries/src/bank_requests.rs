use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_orm::bank_request::{self, Column, Entity};
use fgbudget_orm::{DbConnection, begin_write};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
    QueryOrder,
};

use crate::QueryError;
use crate::validate::{ensure, is_id};

/// The most requests a day any limit may allow, and so the most rows one connection keeps.
pub const MAX_BANK_REQUESTS_PER_DAY: u32 = 1000;
/// The rolling window a connection's requests are counted over.
const WINDOW_HOURS: i64 = 24;

/// A connection's requests to the bridge inside the rolling day.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BankRequestUsage {
    pub count: u32,
    pub last_at: Option<DateTime<Utc>>,
    /// When the oldest counted request leaves the day and one more fits.
    pub frees_at: Option<DateTime<Utc>>,
}

fn ensure_input(connection_id: &str, wanted: u32, limit: u32) -> Result<(), QueryError> {
    ensure(is_id(connection_id), "connection id is malformed")?;
    ensure(
        (1..=MAX_BANK_REQUESTS_PER_DAY).contains(&limit),
        "the daily request limit is out of range",
    )?;
    ensure(
        (1..=limit).contains(&wanted),
        "one read needs more requests than a day allows",
    )
}

/// When each counted request of a connection was sent, oldest first. Compared here, not in
/// SQL: stored times differ in their fraction digits, and text order is only nearly right.
async fn sent_in_window<C: ConnectionTrait>(
    db: &C,
    connection_id: &str,
    now: DateTime<Utc>,
) -> Result<Vec<DateTime<Utc>>, QueryError> {
    let start = now - TimeDelta::hours(WINDOW_HOURS);
    let rows = Entity::find()
        .filter(Column::ConnectionId.eq(connection_id))
        .order_by_asc(Column::SentAt)
        .order_by_asc(Column::Id)
        .all(db)
        .await?;
    let mut sent: Vec<DateTime<Utc>> = rows
        .into_iter()
        .map(|row| row.sent_at)
        .filter(|at| *at > start)
        .collect();
    sent.sort_unstable();
    Ok(sent)
}

/// The moment `wanted` more requests fit under `limit`: when the request that stands in the
/// way leaves the window. None when they fit now.
fn free_at(sent: &[DateTime<Utc>], wanted: u32, limit: u32) -> Option<DateTime<Utc>> {
    let used = u32::try_from(sent.len()).unwrap_or(u32::MAX);
    let over = used.saturating_add(wanted).checked_sub(limit)?;
    let blocking = usize::try_from(over).ok()?.checked_sub(1)?;
    let last = sent.get(blocking).or(sent.last())?;
    Some(*last + TimeDelta::hours(WINDOW_HOURS))
}

/// Counts `wanted` requests against a connection's rolling day before they are sent, all or
/// none. None: they are recorded and may be sent. Otherwise nothing is recorded, and the
/// answer is the moment they would fit. Rows past the window are deleted on the way.
pub async fn reserve_bank_requests(
    db: &DbConnection,
    connection_id: &str,
    wanted: u32,
    limit: u32,
    now: DateTime<Utc>,
) -> Result<Option<DateTime<Utc>>, QueryError> {
    ensure_input(connection_id, wanted, limit)?;
    let txn = begin_write(db).await?;
    // A day of slack: a row at the edge is judged by `sent_in_window`, not by text order.
    Entity::delete_many()
        .filter(Column::SentAt.lt(now - TimeDelta::hours(2 * WINDOW_HOURS)))
        .exec(&txn)
        .await?;
    let sent = sent_in_window(&txn, connection_id, now).await?;
    let wait = free_at(&sent, wanted, limit);
    if wait.is_none() {
        for _ in 0..wanted {
            let row = bank_request::ActiveModel {
                connection_id: Set(connection_id.to_owned()),
                sent_at: Set(now),
                ..Default::default()
            };
            row.insert(&txn).await?;
        }
    }
    txn.commit().await?;
    Ok(wait)
}

/// Counts requests that were already sent, such as followed redirects, with no limit asked:
/// what the bridge saw is what the day's count must hold.
pub async fn record_bank_requests(
    db: &DbConnection,
    connection_id: &str,
    sent: u32,
    now: DateTime<Utc>,
) -> Result<(), QueryError> {
    ensure(is_id(connection_id), "connection id is malformed")?;
    ensure(
        sent <= MAX_BANK_REQUESTS_PER_DAY * 4,
        "more requests than a read can send",
    )?;
    let txn = begin_write(db).await?;
    for _ in 0..sent {
        let row = bank_request::ActiveModel {
            connection_id: Set(connection_id.to_owned()),
            sent_at: Set(now),
            ..Default::default()
        };
        row.insert(&txn).await?;
    }
    txn.commit().await?;
    Ok(())
}

/// What `reserve_bank_requests` would answer, without recording anything.
pub async fn bank_requests_wait<C: ConnectionTrait>(
    db: &C,
    connection_id: &str,
    wanted: u32,
    limit: u32,
    now: DateTime<Utc>,
) -> Result<Option<DateTime<Utc>>, QueryError> {
    ensure_input(connection_id, wanted, limit)?;
    let sent = sent_in_window(db, connection_id, now).await?;
    Ok(free_at(&sent, wanted, limit))
}

/// How many requests a connection sent in the rolling day, when the last one went and when
/// the oldest leaves it.
pub async fn bank_request_usage<C: ConnectionTrait>(
    db: &C,
    connection_id: &str,
    now: DateTime<Utc>,
) -> Result<BankRequestUsage, QueryError> {
    ensure(is_id(connection_id), "connection id is malformed")?;
    let sent = sent_in_window(db, connection_id, now).await?;
    Ok(BankRequestUsage {
        count: u32::try_from(sent.len()).unwrap_or(u32::MAX),
        last_at: sent.last().copied(),
        frees_at: sent.first().map(|at| *at + TimeDelta::hours(WINDOW_HOURS)),
    })
}
