use std::sync::Arc;

use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use fgbudget_auth::Actor;
use fgbudget_reference::{
    DecidedBy, Document, DocumentState, Job, JobFailure, JobState, Lifespan, ReferenceError, Source,
};
use fgbudget_reference_jobs::{JobError, ReferenceJobs};
use fgbudget_wire::{
    ReferenceCountsData, ReferenceDecidedBy, ReferenceDocumentData, ReferenceJobData,
    ReferenceJobFailure, ReferenceJobState, ReferenceLifespan, ReferenceResultData,
    ReferenceRuleData, ReferenceScopeData, ReferenceSource, ReferenceState,
};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::registry_error;

/// The reference service, or none while the feature is off.
pub(crate) fn service(state: &AppState) -> Option<&Arc<ReferenceJobs>> {
    state.bridge.as_ref().and_then(|worker| worker.reference())
}

/// Refuses while reference data is off. Lists and the summary answer empty instead.
pub(crate) fn ensure_enabled(state: &AppState) -> Result<&Arc<ReferenceJobs>, ApiError> {
    service(state).ok_or_else(|| ApiError::feature_disabled("Reference data is off on this server"))
}

/// Only a signed-in person or a consented MCP writer may change documents and jobs.
pub(crate) fn ensure_person(actor: &Actor) -> Result<(), ApiError> {
    if actor.is_session() || actor.is_mcp_budget_manager() {
        Ok(())
    } else {
        Err(ApiError::unauthorized(
            "Sign in to change reference data; an API key cannot",
        ))
    }
}

pub(crate) fn reference_error(error: ReferenceError) -> ApiError {
    match error {
        ReferenceError::Invalid(rule) => ApiError::invalid(rule),
        ReferenceError::TooLong(most) => {
            ApiError::invalid(format!("A document holds at most {most} characters"))
        }
        ReferenceError::TooMany(most) => {
            ApiError::conflict(format!("A budget keeps at most {most} reference documents"))
        }
        ReferenceError::Db(error) => error.into(),
        ReferenceError::Query(error) => error.into(),
        ReferenceError::Budget(error) => fgbudget_handlers::errors::read_error(error),
        ReferenceError::Registry(error) => registry_error(&error),
        ReferenceError::FileNotFound => ApiError::not_found("Budget not found"),
        ReferenceError::Stored(what) => {
            tracing::error!(error = what, "a reference record could not be read");
            ApiError::panic("Internal server error")
        }
    }
}

pub(crate) fn job_error(error: JobError) -> ApiError {
    match error {
        JobError::Invalid(rule) => ApiError::invalid(rule),
        error @ JobError::TooMany { .. } => ApiError::invalid(error.to_string()),
        JobError::Reference(error) => reference_error(error),
        JobError::Budget(error) => fgbudget_handlers::errors::read_error(error),
        JobError::Server(error) => error.into(),
        JobError::Registry(error) => registry_error(&error),
        JobError::File(_) => ApiError::not_found("Budget not found"),
        JobError::Db(error) => error.into(),
        other => {
            tracing::error!(error = %other, "a reference job could not run");
            ApiError::panic("Internal server error")
        }
    }
}

pub(crate) fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub(crate) fn day(text: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map_err(|_| ApiError::invalid("A day is written YYYY-MM-DD"))
}

pub(crate) fn lifespan_of(
    kind: ReferenceLifespan,
    until: Option<&str>,
    today: NaiveDate,
) -> Result<Lifespan, ApiError> {
    let kind = match kind {
        ReferenceLifespan::Job => "job",
        ReferenceLifespan::Until => "until",
        ReferenceLifespan::Forever => "forever",
    };
    let until = until.map(day).transpose()?;
    Lifespan::parse(kind, until, today).map_err(reference_error)
}

pub(crate) fn source_of(source: ReferenceSource) -> Source {
    match source {
        ReferenceSource::Paste => Source::Paste,
        ReferenceSource::Upload => Source::Upload,
    }
}

pub(crate) fn state_data(state: DocumentState) -> ReferenceState {
    match state {
        DocumentState::Active => ReferenceState::Active,
        DocumentState::Expiring => ReferenceState::Expiring,
        DocumentState::Stale => ReferenceState::Stale,
        DocumentState::Done => ReferenceState::Done,
    }
}

pub(crate) fn state_of(state: ReferenceState) -> DocumentState {
    match state {
        ReferenceState::Active => DocumentState::Active,
        ReferenceState::Expiring => DocumentState::Expiring,
        ReferenceState::Stale => DocumentState::Stale,
        ReferenceState::Done => DocumentState::Done,
    }
}

/// One document as a list shows it, its state on `today`.
pub(crate) fn document_data(
    document: Document,
    today: NaiveDate,
    expiring_days: u32,
) -> ReferenceDocumentData {
    let state = document.state(today, expiring_days);
    ReferenceDocumentData {
        source: match document.source {
            Source::Paste => ReferenceSource::Paste,
            Source::Upload => ReferenceSource::Upload,
        },
        lifespan: match document.lifespan {
            Lifespan::Job => ReferenceLifespan::Job,
            Lifespan::Until(_) => ReferenceLifespan::Until,
            Lifespan::Forever => ReferenceLifespan::Forever,
        },
        until: document.lifespan.until().map(|day| day.to_string()),
        state: state_data(state),
        id: document.id,
        title: document.title,
        file_name: document.file_name,
        chars: document.chars,
        lines: document.lines,
        context_terms: document.context_terms,
        created_at: rfc3339(document.created_at),
        updated_at: rfc3339(document.updated_at),
        done_at: document.done_at.map(rfc3339),
    }
}

fn decided_data(by: DecidedBy) -> ReferenceDecidedBy {
    match by {
        DecidedBy::Rule => ReferenceDecidedBy::Rule,
        DecidedBy::Model => ReferenceDecidedBy::Model,
    }
}

fn failure_data(failure: JobFailure) -> ReferenceJobFailure {
    match failure {
        JobFailure::Interrupted => ReferenceJobFailure::Interrupted,
        JobFailure::Budget => ReferenceJobFailure::Budget,
        JobFailure::Document => ReferenceJobFailure::Document,
        JobFailure::Proposals => ReferenceJobFailure::Proposals,
    }
}

pub(crate) fn job_data(job: Job) -> ReferenceJobData {
    let counts = job.counts;
    ReferenceJobData {
        state: match job.state {
            JobState::Running => ReferenceJobState::Running,
            JobState::Done => ReferenceJobState::Done,
            JobState::Failed => ReferenceJobState::Failed,
        },
        failure: job.failure.map(failure_data),
        scope: ReferenceScopeData {
            from: job.scope.from.to_string(),
            to: job.scope.to.to_string(),
            account_id: job.scope.account_id,
            include_categorized: job.scope.include_categorized,
            use_model: job.scope.use_model,
        },
        rules: job
            .rules
            .into_iter()
            .map(|rule| ReferenceRuleData {
                contains: rule.contains,
                category_id: rule.category_id,
            })
            .collect(),
        counts: ReferenceCountsData {
            in_scope: counts.in_scope,
            entries: counts.entries,
            tied: counts.tied,
            unclear: counts.unclear,
            by_rule: counts.by_rule,
            by_model: counts.by_model,
            unchanged: counts.unchanged,
            proposed: counts.proposed,
            not_proposed: counts.not_proposed,
            model_failed: counts.model_failed,
        },
        results: job
            .results
            .into_iter()
            .map(|result| ReferenceResultData {
                transaction_id: result.transaction_id,
                entry: result.entry,
                category_id: result.category_id,
                decided_by: decided_data(result.decided_by),
                is_proposed: result.is_proposed,
            })
            .collect(),
        id: job.id,
        document_id: job.document_id,
        proposal_ids: job.proposal_ids,
        started_at: rfc3339(job.started_at),
        finished_at: job.finished_at.map(rfc3339),
    }
}

/// One line of the activity log for an act on reference data: ids only.
pub(crate) async fn log(
    state: &AppState,
    actor: &Actor,
    file_id: &str,
    (code, subject): (&'static str, &str),
) {
    let entry = fgbudget_activity_log::Entry::new(
        file_id,
        fgbudget_handlers::filing::actor_of(actor),
        code,
        subject,
    );
    let entry = entry.by(Some(&actor.user_id));
    fgbudget_activity_log::record(&state.db, entry, Utc::now()).await;
}
