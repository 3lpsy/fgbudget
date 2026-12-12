use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use fgbudget_activity_log::{Actor as LogActor, Entry, codes, record};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::Proposer;
use fgbudget_orm::{DbConnection, file};
use fgbudget_proposals::Origin;
use fgbudget_reference::{
    Document, Finished, Job, JobCounts, JobFailure, JobResult, fail_job, find_document, finish_job,
    interrupt_job,
};
use fgbudget_reference_jobs::Decision;
use fgbudget_trace_context::{Operation, Unit};
use fgbudget_wire::ProposalActionData;
use serde_json::json;

use super::data::service;

/// Tries at marking interrupted a job whose run ended unrecorded.
const ENDING_ATTEMPTS: u32 = 5;

/// Runs a started job after its request answered, as a trace of its own. A server that
/// stops meanwhile leaves it running, and the next start marks it interrupted.
pub(crate) fn spawn_run(state: AppState, budget: file::Model, job: Job, document: Document) {
    let unit = Unit::new(Operation::ReferenceJob)
        .with_budget(&budget.id)
        .with_run(&job.id);
    let (db, file_id, job_id) = (state.db.clone(), budget.id.clone(), job.id.clone());
    let running = tokio::spawn(unit.run(run(state, budget, job, document)));
    tokio::spawn(async move {
        // Ended, a panic included: whatever it did not record must not hold the budget's slot.
        let _ = running.await;
        ensure_ended(&db, &file_id, &job_id).await;
    });
}

/// Marks a job interrupted when its run ended with it still running, as when its last write
/// failed: one left running refuses every new job of its budget until a restart.
async fn ensure_ended(db: &DbConnection, file_id: &str, job_id: &str) {
    for attempt in 0..ENDING_ATTEMPTS {
        match interrupt_job(db, file_id, job_id, Utc::now()).await {
            Ok(false) => return,
            Ok(true) => {
                tracing::warn!(budget_id = %file_id, job_id = %job_id, "a reference job's run ended unrecorded; marked interrupted");
                return;
            }
            Err(error) => {
                tracing::warn!(budget_id = %file_id, job_id = %job_id, error = %error, "a reference job's end could not be marked yet");
                tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
            }
        }
    }
}

async fn fail(state: &AppState, file_id: &str, job: &Job, failure: JobFailure, counts: JobCounts) {
    let failed = fail_job(&state.db, file_id, &job.id, failure, counts, Utc::now()).await;
    if let Err(error) = failed {
        tracing::warn!(budget_id = %file_id, job_id = %job.id, error = %error, "a reference job's failure was not kept");
    }
    tracing::info!(budget_id = %file_id, job_id = %job.id, failure = failure.as_str(), "reference job failed");
}

async fn run(state: AppState, budget: file::Model, job: Job, document: Document) {
    let Some(jobs) = service(&state).map(Arc::clone) else {
        return;
    };
    let file_id = budget.id.clone();
    let outcome = match jobs.run(&file_id, &job, &document, Utc::now()).await {
        Ok(outcome) => outcome,
        Err(error) => {
            tracing::warn!(budget_id = %file_id, job_id = %job.id, error = %error, "a reference job could not read its budget");
            return fail(
                &state,
                &file_id,
                &job,
                JobFailure::Budget,
                JobCounts::default(),
            )
            .await;
        }
    };
    if !state.proposals.settings().enabled {
        return fail(
            &state,
            &file_id,
            &job,
            JobFailure::Proposals,
            outcome.counts,
        )
        .await;
    }
    // Deleted while it ran: its decisions are not filed.
    let kept = find_document(&state.db, &file_id, &document.id).await;
    if !matches!(kept, Ok(Some(_))) {
        return fail(&state, &file_id, &job, JobFailure::Document, outcome.counts).await;
    }
    let scope = BudgetScope::for_server(
        Arc::clone(&state.budgets),
        state.db.clone(),
        Arc::clone(&state.scope),
        budget,
    );
    let note = format!("From reference data: {}", document.title);
    let (proposal_ids, is_proposed) =
        propose(&state, &scope, &job, &outcome.decisions, &note).await;
    let mut counts = outcome.counts;
    let proposed = is_proposed.iter().filter(|is| **is).count();
    counts.proposed = u32::try_from(proposed).unwrap_or(u32::MAX);
    counts.not_proposed = u32::try_from(is_proposed.len() - proposed).unwrap_or(u32::MAX);
    let results = outcome
        .decisions
        .into_iter()
        .zip(is_proposed)
        .map(|(decision, is_proposed)| JobResult {
            transaction_id: decision.transaction_id,
            entry: decision.entry,
            category_id: decision.category_id,
            decided_by: decision.decided_by,
            is_proposed,
        })
        .collect();
    let ended = Utc::now();
    let finished = Finished {
        counts,
        proposal_ids,
        results,
    };
    if let Err(error) = finish_job(&state.db, &file_id, &job.id, finished, ended).await {
        tracing::warn!(budget_id = %file_id, job_id = %job.id, error = %error, "a reference job's end was not kept");
        return;
    }
    let detail = json!({ "proposed": counts.proposed, "not_proposed": counts.not_proposed });
    let entry = Entry::new(
        &file_id,
        LogActor::Reference,
        codes::REFERENCE_JOB_FINISHED,
        &job.id,
    );
    let entry = entry.by(job.created_by.as_deref()).with_detail(detail);
    record(&state.db, entry, ended).await;
    tracing::info!(
        budget_id = %file_id,
        job_id = %job.id,
        tied = counts.tied,
        proposed = counts.proposed,
        not_proposed = counts.not_proposed,
        model_failed = counts.model_failed,
        "reference job finished"
    );
}

/// Files one proposal per category, in chunks a bulk request may name. A refusal, such as
/// a full queue, leaves its transactions unproposed.
async fn propose(
    state: &AppState,
    scope: &BudgetScope,
    job: &Job,
    decisions: &[Decision],
    note: &str,
) -> (Vec<String>, Vec<bool>) {
    let mut by_category: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, decision) in decisions.iter().enumerate() {
        by_category
            .entry(&decision.category_id)
            .or_default()
            .push(index);
    }
    let most = (state.bulk_max_items as usize).max(1);
    let mut proposal_ids = Vec::new();
    let mut is_proposed = vec![false; decisions.len()];
    for (category_id, indexes) in by_category {
        for chunk in indexes.chunks(most) {
            let ids = chunk
                .iter()
                .map(|index| decisions[*index].transaction_id.clone());
            let action = ProposalActionData::SetCategory {
                transaction_ids: ids.collect(),
                category_id: Some(category_id.to_owned()),
            };
            let proposer = Proposer {
                origin: Origin::Reference,
                origin_ref: Some(job.id.clone()),
                user_id: job.created_by.clone(),
                actor: LogActor::Reference,
            };
            let filed = state
                .filing
                .file(state, scope, &action, proposer, note.to_owned());
            match filed.await {
                Ok(stored) => {
                    proposal_ids.push(stored.id);
                    for index in chunk {
                        is_proposed[*index] = true;
                    }
                }
                Err(error) => {
                    tracing::info!(budget_id = %scope.file().id, job_id = %job.id, status = error.status(), "a reference proposal was not filed");
                }
            }
        }
    }
    (proposal_ids, is_proposed)
}
