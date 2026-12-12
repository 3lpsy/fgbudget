use chrono::{DateTime, Duration, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_queries::{QueryError, prune_notices};

/// How long the feed remembers (`[notices]` in the config).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    pub max_age_days: u32,
    pub max_count: u32,
}

/// Deletes the notices last seen more than `max_age_days` ago and the oldest past
/// `max_count`, dismissed or not. Returns how many went.
pub async fn prune(
    db: &DbConnection,
    retention: Retention,
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    let older_than = now - Duration::days(i64::from(retention.max_age_days));
    prune_notices(db, older_than, u64::from(retention.max_count)).await
}
