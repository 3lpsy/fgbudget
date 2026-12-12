use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_reference::delete_document;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, log, reference_error};

/// Deletes a document with its jobs. Proposals its jobs filed stay for a person to decide.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    let gone = delete_document(&state.db, file_id, id).await;
    if !gone.map_err(reference_error)? {
        return Err(ApiError::not_found("Document not found"));
    }
    log(state, actor, file_id, (codes::REFERENCE_DELETED, id)).await;
    tracing::info!(budget_id = %file_id, document_id = %id, "reference document deleted");
    Ok(ResponseData::from_data(()))
}
