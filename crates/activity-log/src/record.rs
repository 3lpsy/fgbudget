use chrono::{DateTime, Duration, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_queries::{NewActivity, QueryError, prune_activity, record_activity};
use fgbudget_utils::error_chain;

use crate::Entry;

/// Appends an entry. It never fails the caller: the change it describes is already made,
/// and an entry that cannot be stored is logged instead.
pub async fn record(db: &DbConnection, entry: Entry, now: DateTime<Utc>) {
    let new = NewActivity {
        detail: entry.stored_detail(),
        file_id: entry.file_id,
        actor: entry.actor.as_str().to_owned(),
        user_id: entry.user_id,
        action: entry.action.to_owned(),
        subject: entry.subject,
    };
    if let Err(error) = record_activity(db, new, now).await {
        tracing::error!(error = %error_chain(&error), "an activity entry could not be stored");
    }
}

/// Deletes the entries older than `days`. Returns how many went.
pub async fn prune(db: &DbConnection, days: u32, now: DateTime<Utc>) -> Result<u64, QueryError> {
    prune_activity(db, now - Duration::days(i64::from(days))).await
}
