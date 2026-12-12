use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use fgbudget_activity::{Activity, jobs};
use fgbudget_config::Config;
use fgbudget_handlers::AppState;
use fgbudget_orm::DbConnection;
use fgbudget_reference::{interrupt_running, prune_documents};
use fgbudget_writes::{Tz, local_day};

/// How often documents past their retention are deleted.
const EVERY: Duration = Duration::from_secs(3600);

// One prune. False when it failed.
async fn pass(db: &DbConnection, timezone: Tz, retention_days: u32) -> bool {
    let now = Utc::now();
    match prune_documents(db, local_day(timezone, now), now, retention_days).await {
        Ok(0) => true,
        Ok(pruned) => {
            tracing::info!(pruned, "stale and done reference documents deleted");
            true
        }
        Err(error) => {
            tracing::error!(%error, "reference documents could not be pruned");
            false
        }
    }
}

/// While reference data is on: marks jobs a stop cut off, before any request can start one,
/// then deletes documents past their retention now and every hour.
pub(crate) async fn keep(state: &AppState, config: &Config) {
    let reference = config.bridge.reference;
    if !reference.enabled {
        return;
    }
    let db = state.db.clone();
    match interrupt_running(&db, Utc::now()).await {
        Ok(0) => {}
        Ok(interrupted) => tracing::warn!(interrupted, "interrupted reference jobs marked failed"),
        Err(error) => tracing::error!(%error, "interrupted reference jobs could not be marked"),
    }
    let activity: Arc<Activity> = state.observe.activity.clone();
    let timezone = config.timezone;
    let every = i64::try_from(EVERY.as_secs()).unwrap_or(i64::MAX);
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(EVERY);
        loop {
            ticks.tick().await;
            activity.started(jobs::REFERENCE_UPKEEP, Utc::now().timestamp());
            let is_ok = pass(&db, timezone, reference.retention_days).await;
            let now = Utc::now().timestamp();
            activity.finished(jobs::REFERENCE_UPKEEP, now, is_ok);
            activity.scheduled(jobs::REFERENCE_UPKEEP, Some(now.saturating_add(every)));
        }
    });
}
