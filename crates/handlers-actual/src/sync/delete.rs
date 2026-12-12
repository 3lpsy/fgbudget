use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use fgbudget_actual_wire::{FileRequest, OkStatus};
use fgbudget_extractors::{Actor, ActualError, ActualJson};
use fgbudget_handlers::AppState;
use fgbudget_queries::set_file_deleted;
use serde_json::Value;

use super::file::{ensure_owner, existing, locked};
use super::refusal::{SyncRefusal, query, text};

/// What JavaScript reads as no value at all: upstream's `!fileId`.
fn is_falsy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null | Value::Bool(false)) => true,
        Some(Value::String(text)) => text.is_empty(),
        Some(Value::Number(number)) => number.as_f64() == Some(0.0),
        Some(_) => false,
    }
}

/// `POST /sync/delete-user-file`: tombstones a file, for its owner or an admin. As upstream,
/// the blob, the log and the live copy stay on disk; the file only stops being served.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<FileRequest>,
) -> Result<Json<OkStatus>, SyncRefusal> {
    if is_falsy(request.file_id.as_ref()) {
        let status = StatusCode::UNPROCESSABLE_ENTITY;
        let required = ActualError::new(status, "unprocessable-entity");
        return Err(required.with_details("fileId-required").into());
    }
    let missing = || text("file-not-found");
    let file = existing(&state, request.file_id(), missing()).await?;
    ensure_owner(&actor, &file)?;
    let (mut lease, file) = locked(&state, &file, missing()).await?;
    set_file_deleted(&state.db, &file.id).await.map_err(query)?;
    lease.close().await;
    tracing::info!(budget_id = %file.id, "file deleted");
    Ok(Json(OkStatus::new()))
}
