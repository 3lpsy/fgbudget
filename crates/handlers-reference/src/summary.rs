use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::count_documents;
use fgbudget_wire::ReferenceSummaryData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{reference_error, service};

/// The counts of a budget's documents and the limits; all zero while the feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
) -> Result<ResponseData<ReferenceSummaryData>, ApiError> {
    let Some(jobs) = service(state) else {
        return Ok(ResponseData::from_data(ReferenceSummaryData::default()));
    };
    let settings = jobs.settings();
    let today = jobs.today(Utc::now());
    let counts = count_documents(&state.db, &scope.file().id, today, settings.expiring_days);
    let counts = counts.await.map_err(reference_error)?;
    Ok(ResponseData::from_data(ReferenceSummaryData {
        enabled: true,
        max_pdf_bytes: if settings.pdf_enabled && fgbudget_reference_pdf::SUPPORTED {
            fgbudget_reference_pdf::MAX_BYTES as u32
        } else {
            0
        },
        is_model_on: jobs.is_model_on(),
        is_proposals_on: state.proposals.settings().enabled,
        active: counts.active,
        expiring: counts.expiring,
        stale: counts.stale,
        done: counts.done,
        max_documents: settings.max_documents,
        max_document_chars: settings.max_document_chars,
        context_chars: settings.context_chars,
    }))
}
