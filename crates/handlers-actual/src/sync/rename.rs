use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{FileRequest, OkStatus};
use fgbudget_extractors::{Actor, ActualJson};
use fgbudget_handlers::AppState;
use fgbudget_queries::{is_file_name, set_file_name};
use serde_json::Value;

use super::file::{ensure_reader, existing};
use super::refusal::{SyncRefusal, query, text};

/// `POST /sync/update-user-filename`: renames a file. As upstream, anyone who may open the
/// file may rename it, not only its owner. A request without a name changes nothing.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<FileRequest>,
) -> Result<Json<OkStatus>, SyncRefusal> {
    let file = existing(&state, request.file_id(), text("file-not-found")).await?;
    ensure_reader(&state, &actor, &file).await?;
    match &request.name {
        None | Some(Value::Null) => {}
        Some(Value::String(name)) if is_file_name(name) => {
            let renamed = set_file_name(&state.db, &file.id, name).await;
            renamed.map_err(query)?;
        }
        Some(_) => return Err(text("invalid name")),
    }
    Ok(Json(OkStatus::new()))
}
