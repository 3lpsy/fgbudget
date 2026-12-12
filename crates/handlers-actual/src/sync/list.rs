use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{ListedFile, OkReply};
use fgbudget_extractors::Actor;
use fgbudget_handlers::AppState;
use fgbudget_queries::{list_file_users, list_visible_files};

use super::refusal::{SyncRefusal, query};
use super::users::users_with_access;

/// `GET /sync/list-user-files`: every file for an admin, else the files the caller owns or
/// was given. Tombstones are left out. Unverified against a client.
pub async fn get(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<OkReply<Vec<ListedFile>>>, SyncRefusal> {
    let files = list_visible_files(&state.db, &actor.user_id, actor.is_admin()).await;
    let files = files.map_err(query)?;
    let mut users = list_file_users(&state.db, &files).await.map_err(query)?;
    let listed = files.into_iter().map(|file| ListedFile {
        deleted: 0,
        users_with_access: users_with_access(&mut users, &file.id),
        file_id: file.id,
        group_id: file.group_id,
        name: file.name,
        encrypt_key_id: None,
        owner: file.owner_id,
    });
    Ok(Json(OkReply::new(listed.collect())))
}
