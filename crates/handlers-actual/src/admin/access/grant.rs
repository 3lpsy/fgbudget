use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{AccessRequest, Empty, OkReply};
use fgbudget_extractors::{Actor, ActualError, ActualJson};
use fgbudget_handlers::AppState;
use fgbudget_queries::{QueryError, find_user, grant_file_access, has_file_access};

use crate::admin::file::{administered_file, file_denied};
use crate::error::{query_error, refused};

/// `POST /admin/access`: gives a user a file, for the file's owner or an admin. A user id that
/// names nobody is refused with a reason, where upstream fails with a 500.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<AccessRequest>,
) -> Result<Json<OkReply<Empty>>, ActualError> {
    let file_id = request.file_id.as_deref();
    let file = administered_file(&state, &actor, file_id, file_denied()).await?;
    let user_id = request.user_id.unwrap_or_default();
    if user_id.is_empty() {
        return Err(refused("user-cant-be-empty", "User cannot be empty"));
    }
    let already = || refused("user-already-have-access", "User already have access");
    let has_access = has_file_access(&state.db, &file.id, &user_id).await;
    if file.owner_id == user_id || has_access.map_err(query_error)? {
        return Err(already());
    }
    let user = find_user(&state.db, &user_id).await.map_err(query_error)?;
    let user = user.ok_or_else(|| refused("user-not-found", "User not found"))?;
    let granted = grant_file_access(&state.db, &file.id, &user.id).await;
    granted.map_err(|error| match error {
        QueryError::Exists => already(),
        other => query_error(other),
    })?;
    tracing::info!(budget_id = %file.id, granted_user_id = %user.id, "file access granted");
    Ok(Json(OkReply::new(Empty {})))
}
