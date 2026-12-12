use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use fgbudget_activity::{Activity, jobs};
use fgbudget_config::Config;
use fgbudget_handlers::{AppState, ProposalSettings, Proposals};
use fgbudget_orm::DbConnection;

/// How often proposals expire and old ones and old activity entries are deleted.
const EVERY: Duration = Duration::from_secs(3600);
/// An approval still claimed after this long was cut off: no request runs that long.
const INTERRUPTED_AFTER_MINUTES: i64 = 15;

pub(crate) fn settings(config: &Config) -> ProposalSettings {
    let proposals = config.proposals;
    ProposalSettings {
        enabled: proposals.enabled,
        expire_after: chrono::Duration::days(i64::from(proposals.expire_days)),
        retention: chrono::Duration::days(i64::from(proposals.retention_days)),
        max_pending: proposals.max_pending,
        api_keys_may_approve: proposals.api_keys_may_approve,
    }
}

// One pass. False when a step failed; each is tried whatever the others did.
async fn pass(
    proposals: &Proposals,
    db: &DbConnection,
    activity_days: u32,
    is_start: bool,
) -> bool {
    let now = Utc::now();
    // At start no approval can be under way, so every claim found was interrupted.
    let cut_off = if is_start {
        now
    } else {
        now - chrono::Duration::minutes(INTERRUPTED_AFTER_MINUTES)
    };
    let interrupted = proposals.recover(cut_off).await;
    let kept = proposals.upkeep(now).await;
    let pruned = fgbudget_activity_log::prune(db, activity_days, now).await;
    match &interrupted {
        Ok(0) => {}
        Ok(interrupted) => tracing::warn!(interrupted, "interrupted approvals marked failed"),
        Err(error) => tracing::error!(%error, "interrupted approvals could not be marked"),
    }
    match &kept {
        Ok(kept) if kept.expired + kept.removed > 0 => {
            tracing::info!(
                expired = kept.expired,
                removed = kept.removed,
                "proposals kept"
            );
        }
        Ok(_) => {}
        Err(error) => tracing::error!(%error, "proposals could not be expired or pruned"),
    }
    match &pruned {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "old activity entries pruned"),
        Err(error) => tracing::error!(%error, "the activity log could not be pruned"),
    }
    interrupted.is_ok() && kept.is_ok() && pruned.is_ok()
}

/// Keeps proposals and the activity log within their settings, now and every hour while
/// the server runs.
pub(crate) fn keep(state: &AppState, config: &Config) {
    let (proposals, db) = (state.proposals.clone(), state.db.clone());
    let activity: Arc<Activity> = state.observe.activity.clone();
    let activity_days = config.activity_log.retention_days;
    let every = i64::try_from(EVERY.as_secs()).unwrap_or(i64::MAX);
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(EVERY);
        let mut is_start = true;
        loop {
            ticks.tick().await;
            activity.started(jobs::PROPOSAL_UPKEEP, Utc::now().timestamp());
            let is_ok = pass(&proposals, &db, activity_days, is_start).await;
            is_start = false;
            let now = Utc::now().timestamp();
            activity.finished(jobs::PROPOSAL_UPKEEP, now, is_ok);
            activity.scheduled(jobs::PROPOSAL_UPKEEP, Some(now.saturating_add(every)));
        }
    });
}
