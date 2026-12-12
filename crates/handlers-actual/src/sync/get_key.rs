use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{FileKey, FileRequest, OkReply};
use fgbudget_extractors::{Actor, ActualJson};
use fgbudget_handlers::AppState;

use super::file::{ensure_reader, existing};
use super::refusal::{SyncRefusal, text};

/// `POST /sync/user-get-key`: the file's encryption key details, which are all null because
/// no file here has a key. A client asks before a reset and reads null as "no key".
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<FileRequest>,
) -> Result<Json<OkReply<FileKey>>, SyncRefusal> {
    let file = existing(&state, request.file_id(), text("file-not-found")).await?;
    ensure_reader(&state, &actor, &file).await?;
    Ok(Json(OkReply::new(FileKey::default())))
}
