use fgbudget_auth::Actor;
use fgbudget_queries::list_visible_files;
use fgbudget_wire::{BudgetJobData, BudgetJobsData, JobData, LogBufferData, StatusData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::features::features;
use crate::AppState;

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

pub fn budget_jobs_for(worker: &dyn WorkerControl, id: &str) -> BudgetJobsData {
    let status = worker.file_status(id);
    let job = |job: &fgbudget_worker_api::FileJobStatus| BudgetJobData {
        name: job.job.status_name().to_owned(),
        last_run_at: job.last_run.map(|at| at.timestamp()),
        last_ok: job.last_ok,
        next_run_at: job.next_run.map(|at| at.timestamp()),
    };
    BudgetJobsData {
        budget_id: id.to_owned(),
        running: status.running,
        jobs: status.jobs.iter().map(job).collect(),
    }
}

/// The steps of each budget the actor may open: every budget for an admin, else the ones
/// they own or were given. Ids, times and outcomes; nothing a budget holds.
async fn budget_jobs(
    state: &AppState,
    actor: &Actor,
    worker: &dyn WorkerControl,
) -> Result<Vec<BudgetJobsData>, ApiError> {
    let files = list_visible_files(&state.db, &actor.user_id, actor.is_admin()).await?;
    Ok(files
        .iter()
        .map(|file| budget_jobs_for(worker, &file.id))
        .collect())
}

/// What the server is doing: how each job last went, for the server and for each budget the
/// actor may open, and a few facts about the process. Switches, ids, times and counts;
/// nothing a deployment keeps private.
pub async fn handle(state: &AppState, actor: &Actor) -> Result<ResponseData<StatusData>, ApiError> {
    let features = features(state);
    let activity = &state.observe.activity;
    let jobs = activity.jobs().into_iter().map(|job| JobData {
        name: job.name.to_owned(),
        enabled: job.is_enabled,
        running: job.running_since.is_some(),
        last_run_at: job.last_run_at,
        last_ok: job.last_ok,
        next_run_at: job.next_run_at,
    });
    let budgets = match &state.bridge {
        Some(worker) => budget_jobs(state, actor, worker.as_ref()).await?,
        None => Vec::new(),
    };
    let (events, bytes) = state.observe.logs.usage();
    Ok(ResponseData::from_data(StatusData {
        worker_enabled: features.worker,
        bank_sync_enabled: features.bank_sync,
        receipt_inbox_enabled: false,
        ai_categorization_enabled: features.categorizer,
        ai_model: features.model,
        tracing_enabled: features.tracing,
        rum_enabled: features.rum,
        jobs: jobs.collect(),
        budgets,
        open_budgets: count(state.budgets.open_count()),
        open_budget_capacity: count(state.budgets.capacity()),
        uptime_secs: activity.uptime_secs(),
        log_buffer: LogBufferData {
            events: count(events),
            bytes: count(bytes),
        },
    }))
}
