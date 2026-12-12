use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::{Document, NumericDates, document_jobs, find_document, passages};
use fgbudget_reference_jobs::{ReferenceJobs, entries};
use fgbudget_wire::ReferenceDetailData;
use fgbudget_wire_meta::ApiError;

use super::data::{document_data, job_data, reference_error};

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// A document of the scope's budget with its text, or 404.
pub(crate) async fn document(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<Document, ApiError> {
    let found = find_document(&state.db, &scope.file().id, id).await;
    let found = found.map_err(reference_error)?;
    found.ok_or_else(|| ApiError::not_found("Document not found"))
}

pub(crate) async fn numeric_dates(scope: &BudgetScope) -> Result<NumericDates, ApiError> {
    let locale = scope.read().await?.locale().await?;
    Ok(NumericDates::from_actual(&locale.date_format))
}

/// One document in full: its text, what a job and a question would read, its latest jobs.
pub(crate) async fn detail(
    state: &AppState,
    jobs: &ReferenceJobs,
    scope: &BudgetScope,
    document: Document,
    dates: NumericDates,
) -> Result<ReferenceDetailData, ApiError> {
    let listed = document_jobs(&state.db, &scope.file().id, &document.id).await;
    let listed = listed.map_err(reference_error)?;
    let today = jobs.today(Utc::now());
    let text = document.text.clone();
    Ok(ReferenceDetailData {
        entries: count(entries(&text, dates).len()),
        passages: count(passages(&text).len()),
        document: document_data(document, today, jobs.settings().expiring_days),
        text,
        jobs: listed.into_iter().map(job_data).collect(),
    })
}
