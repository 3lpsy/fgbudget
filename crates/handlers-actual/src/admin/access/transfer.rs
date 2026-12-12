use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{Empty, OkReply, TransferRequest};
use fgbudget_extractors::{Actor, ActualError, ActualJson};
use fgbudget_handlers::AppState;
use fgbudget_queries::{find_user, set_file_owner};

use crate::admin::file::{administered_file, file_denied};
use crate::error::{query_error, refused};

/// `POST /admin/access/transfer-ownership/`: hands a file to another user, for its owner or an
/// admin. The new owner must exist, which upstream means to check and does not.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<TransferRequest>,
) -> Result<Json<OkReply<Empty>>, ActualError> {
    let file_id = request.file_id.as_deref();
    let file = administered_file(&state, &actor, file_id, file_denied()).await?;
    let new_user_id = request.new_user_id.unwrap_or_default();
    if new_user_id.is_empty() {
        return Err(refused("user-cant-be-empty", "Username cannot be empty"));
    }
    let user = find_user(&state.db, &new_user_id).await;
    let user = user.map_err(query_error)?;
    let user = user.ok_or_else(|| refused("new-user-not-found", "New user not found"))?;
    let moved = set_file_owner(&state.db, &file.id, &user.id).await;
    moved.map_err(query_error)?;
    tracing::info!(budget_id = %file.id, new_owner_id = %user.id, "file ownership transferred");
    Ok(Json(OkReply::new(Empty {})))
}
