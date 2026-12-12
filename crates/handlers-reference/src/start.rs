use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::{JobRule, JobScope, NewJob, insert_job};
use fgbudget_reference_jobs::clean_rules;
use fgbudget_wire::{ReferenceJobData, ReferenceJobStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{day, ensure_enabled, ensure_person, job_data, job_error, log, reference_error};
use super::detail::document;
use super::run::spawn_run;

/// Starts a job over a used document: one at a time per budget. It runs after the reply;
/// what it decides is filed as proposals, so they must be on.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: ReferenceJobStoreData,
) -> Result<ResponseData<ReferenceJobData>, ApiError> {
    let jobs = ensure_enabled(state)?;
    ensure_person(actor)?;
    if !state.proposals.settings().enabled {
        return Err(ApiError::feature_disabled(
            "A job files proposals, and proposals are off on this server",
        ));
    }
    if data.use_model && !jobs.is_model_on() {
        return Err(ApiError::feature_disabled(
            "No model is configured on this server",
        ));
    }
    let now = Utc::now();
    let found = document(state, scope, id).await?;
    let settings = jobs.settings();
    if !found
        .state(jobs.today(now), settings.expiring_days)
        .is_used()
    {
        return Err(ApiError::conflict(
            "The document is no longer used; give it a new lifespan",
        ));
    }
    let scope_of_job = JobScope {
        from: day(&data.from)?,
        to: day(&data.to)?,
        account_id: data.account_id,
        include_categorized: data.include_categorized,
        use_model: data.use_model,
    };
    let rules = data.rules.into_iter().map(|rule| JobRule {
        contains: rule.contains,
        category_id: rule.category_id,
    });
    let rules = clean_rules(rules.collect()).map_err(job_error)?;
    let file_id = scope.file().id.clone();
    let held = jobs.check(&file_id, &scope_of_job, &rules, now).await;
    let in_scope = held.map_err(job_error)?;
    let new = NewJob {
        document_id: found.id.clone(),
        scope: scope_of_job,
        rules,
        created_by: Some(actor.user_id.clone()),
    };
    let started = insert_job(&state.db, &file_id, new, now).await;
    let Some(job) = started.map_err(reference_error)? else {
        return Err(ApiError::conflict(
            "A job of this budget is running; wait for it to end",
        ));
    };
    log(
        state,
        actor,
        &file_id,
        (codes::REFERENCE_JOB_STARTED, &job.id),
    )
    .await;
    tracing::info!(budget_id = %file_id, document_id = %found.id, job_id = %job.id, in_scope, "reference job started");
    spawn_run(state.clone(), scope.file().clone(), job.clone(), found);
    Ok(ResponseData::from_data(job_data(job)))
}
