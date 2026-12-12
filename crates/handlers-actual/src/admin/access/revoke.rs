use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{Deletions, FileQuery, IdsRequest, OkReply};
use fgbudget_extractors::{Actor, ActualError, ActualJson, ActualQuery};
use fgbudget_handlers::AppState;
use fgbudget_queries::{MAX_IDS, revoke_file_access};

use crate::admin::file::{administered_file, file_denied};
use crate::admin::users::delete::not_all_deleted;
use crate::error::{query_error, refused};

/// `DELETE /admin/access?fileId=` with the user ids in the body: takes a file back from them,
/// for the file's owner or an admin.
pub async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    ActualQuery(query): ActualQuery<FileQuery>,
    ActualJson(request): ActualJson<IdsRequest>,
) -> Result<Json<OkReply<Deletions>>, ActualError> {
    let file_id = query.file_id.as_deref();
    let file = administered_file(&state, &actor, file_id, file_denied()).await?;
    if request.ids.len() > MAX_IDS {
        return Err(refused("invalid-request", "too many ids"));
    }
    let revoked = revoke_file_access(&state.db, &file.id, &request.ids).await;
    let revoked = revoked.map_err(query_error)?;
    tracing::info!(budget_id = %file.id, revoked, "file access revoked");
    if u64::try_from(request.ids.len()).is_ok_and(|asked| asked == revoked) {
        Ok(Json(OkReply::new(Deletions::default())))
    } else {
        Err(not_all_deleted())
    }
}
