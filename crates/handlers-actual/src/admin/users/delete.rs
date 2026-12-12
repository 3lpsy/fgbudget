use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{Deletions, IdsRequest, OkReply};
use fgbudget_extractors::{Actor, ActualError, ActualJson};
use fgbudget_guards::ensure_admin;
use fgbudget_handlers::AppState;
use fgbudget_queries::{MAX_IDS, delete_user};

use crate::error::{forbidden, query_error, refused};

/// What upstream answers when an id named no user or named the owner. Its details are empty.
pub(crate) fn not_all_deleted() -> ActualError {
    refused("not-all-deleted", "")
}

/// `DELETE /admin/users`, admin. Each deleted user's files go to the owner, and their
/// sessions, keys and access go with them. The owner is skipped, which counts as not deleted.
pub async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<IdsRequest>,
) -> Result<Json<OkReply<Deletions>>, ActualError> {
    ensure_admin(&actor).map_err(|_| forbidden("permission-not-found"))?;
    if request.ids.len() > MAX_IDS {
        return Err(refused("invalid-request", "too many ids"));
    }
    let mut deleted = 0;
    for id in &request.ids {
        if delete_user(&state.db, id).await.map_err(query_error)? {
            tracing::info!(deleted_user_id = %id, "user deleted");
            deleted += 1;
        }
    }
    if deleted == request.ids.len() {
        Ok(Json(OkReply::new(Deletions::default())))
    } else {
        Err(not_all_deleted())
    }
}
