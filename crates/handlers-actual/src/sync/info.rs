use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use fgbudget_actual_wire::{FileInfo, OkReply};
use fgbudget_extractors::{Actor, ActualError};
use fgbudget_handlers::AppState;
use fgbudget_queries::list_file_users;

use super::file::{ensure_reader, existing};
use super::headers::{FILE_ID, Sent, sent};
use super::refusal::{SyncRefusal, query};
use super::users::users_with_access;

/// `GET /sync/get-user-file-info`: the file named by `x-actual-file-id`, for anyone who may
/// open it. A client asks with every download and takes the group id from here. The one file
/// route whose "not found" is the JSON envelope. Unverified against a client.
pub async fn get(
    State(state): State<AppState>,
    actor: Actor,
    headers: HeaderMap,
) -> Result<Json<OkReply<FileInfo>>, SyncRefusal> {
    let file_id = match sent(&headers, FILE_ID) {
        Sent::Once(file_id) => Some(file_id),
        _ => None,
    };
    let missing = ActualError::new(StatusCode::BAD_REQUEST, "file-not-found");
    let file = existing(&state, file_id, missing.into()).await?;
    ensure_reader(&state, &actor, &file).await?;
    let found = list_file_users(&state.db, std::slice::from_ref(&file)).await;
    let mut found = found.map_err(query)?;
    Ok(Json(OkReply::new(FileInfo {
        deleted: 0,
        users_with_access: users_with_access(&mut found, &file.id),
        file_id: file.id,
        group_id: file.group_id,
        name: file.name,
        encrypt_meta: None,
    })))
}
