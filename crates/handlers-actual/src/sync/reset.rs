use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{FileRequest, OkStatus};
use fgbudget_extractors::{Actor, ActualJson};
use fgbudget_handlers::AppState;
use fgbudget_orm::begin_write;
use fgbudget_queries::{QueryError, clear_file_group, delete_sync_group};
use fgbudget_utils::error_chain;

use super::file::{ensure_owner, existing, locked};
use super::refusal::{SyncRefusal, query, text};

/// `POST /sync/reset-user-file`: ends the file's sync group, for its owner or an admin. The
/// group's log and trie are dropped, as upstream deletes the group's database, and the live
/// copy goes with them: the next upload is the new base for every device.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<FileRequest>,
) -> Result<Json<OkStatus>, SyncRefusal> {
    let missing = || text("User or file not found");
    let file = existing(&state, request.file_id(), missing()).await?;
    ensure_owner(&actor, &file)?;
    let (mut lease, file) = locked(&state, &file, missing()).await?;
    let txn = begin_write(&state.db).await;
    let txn = txn.map_err(|error| query(QueryError::from(error)))?;
    clear_file_group(&txn, &file.id).await.map_err(query)?;
    if let Some(group_id) = &file.group_id {
        delete_sync_group(&txn, group_id).await.map_err(query)?;
    }
    let committed = txn.commit().await;
    committed.map_err(|error| query(QueryError::from(error)))?;
    // Without a group the copy is never opened, and the next upload removes it again.
    if let Err(error) = lease.discard_live().await {
        let error = error_chain(&error);
        tracing::warn!(budget_id = %file.id, %error, "the live copy outlived a reset");
    }
    tracing::info!(budget_id = %file.id, "file reset");
    Ok(Json(OkStatus::new()))
}
