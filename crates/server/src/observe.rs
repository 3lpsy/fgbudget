use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use fgbudget_activity::{Activity, JobState, jobs};
use fgbudget_config::Config;
use fgbudget_handlers::Observe;
use fgbudget_logging::LogBuffer;
use fgbudget_notices::{Retention, prune};
use fgbudget_orm::DbConnection;
use fgbudget_worker::{JobResult, JobStatus, Worker};

/// What the server shows of itself, from its settings: the process's log buffer, the stored
/// log when it is kept, its jobs, whether it exports traces and the browser monitoring the UI
/// is told about.
pub(crate) async fn build(config: &Config) -> anyhow::Result<Observe> {
    let log_store = crate::logs::open_store(&config.log, &config.data_dir).await?;
    let activity = Activity::new();
    activity.declare(jobs::DECLARED, config.declared_dir.is_some());
    activity.declare(jobs::NOTICE_RETENTION, true);
    activity.declare(jobs::PROPOSAL_UPKEEP, true);
    activity.declare(jobs::REFERENCE_UPKEEP, config.bridge.reference.enabled);
    Ok(Observe {
        log_store,
        // Without `init` (a test) there is no process buffer, and the Logs page is empty.
        logs: fgbudget_logging::buffer().unwrap_or_else(|| Arc::new(LogBuffer::new(0, 0))),
        activity: Arc::new(activity),
        rum: config.rum.clone(),
        tracing_enabled: config.tracing.enabled,
        slow_request_ms: config.log.slow_request_ms,
    })
}

/// Prunes the notices feed now and every `notices.retention_interval_secs`, while the server runs.
pub(crate) fn keep_notices_pruned(db: DbConnection, config: &Config, activity: Arc<Activity>) {
    let retention = Retention {
        max_age_days: config.notices.max_age_days,
        max_count: config.notices.max_count,
    };
    let interval = Duration::from_secs(config.notices.retention_interval_secs);
    let every = i64::try_from(interval.as_secs()).unwrap_or(i64::MAX);
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(interval);
        loop {
            ticks.tick().await;
            activity.started(jobs::NOTICE_RETENTION, Utc::now().timestamp());
            let pruned = prune(&db, retention, Utc::now()).await;
            match &pruned {
                Ok(0) => {}
                Ok(removed) => tracing::info!(removed, "old notices pruned"),
                Err(error) => tracing::error!(%error, "the notices feed could not be pruned"),
            }
            let now = Utc::now().timestamp();
            activity.finished(jobs::NOTICE_RETENTION, now, pruned.is_ok());
            activity.scheduled(jobs::NOTICE_RETENTION, Some(now.saturating_add(every)));
        }
    });
}

/// The worker's job as the status page names it.
fn job_state(status: JobStatus) -> JobState {
    JobState {
        name: status.job.status_name(),
        is_enabled: status.enabled,
        running_since: None,
        last_run_at: status.last_run.map(|at| at.timestamp()),
        last_ok: status.last_result.map(|result| result == JobResult::Ok),
        next_run_at: status.next_run.map(|at| at.timestamp()),
    }
}

/// Lists the worker's jobs on the status page. The worker keeps their state; this reads it.
pub(crate) fn watch_worker(activity: &Activity, worker: Arc<Worker>) {
    activity.watch(Box::new(move || {
        worker.status().into_iter().map(job_state).collect()
    }));
}
