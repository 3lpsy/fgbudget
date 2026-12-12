use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::find_job;
use fgbudget_wire::ReferenceJobData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, job_data, reference_error};

/// One job: while it runs, its state; after, what it counted and filed.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<ReferenceJobData>, ApiError> {
    ensure_enabled(state)?;
    let found = find_job(&state.db, &scope.file().id, id).await;
    let found = found.map_err(reference_error)?;
    let job = found.ok_or_else(|| ApiError::not_found("Job not found"))?;
    Ok(ResponseData::from_data(job_data(job)))
}
