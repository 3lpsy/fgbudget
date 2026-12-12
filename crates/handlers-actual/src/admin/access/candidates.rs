use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{AccessCandidate, FileQuery};
use fgbudget_extractors::{Actor, ActualError, ActualQuery};
use fgbudget_handlers::AppState;
use fgbudget_queries::list_access_candidates;

use crate::admin::file::{administered_file, file_denied};
use crate::error::query_error;

/// `GET /admin/access/users?fileId=`: every enabled user with whether the file is theirs or
/// was given to them, as a bare array, for the file's owner or an admin.
pub async fn get(
    State(state): State<AppState>,
    actor: Actor,
    ActualQuery(query): ActualQuery<FileQuery>,
) -> Result<Json<Vec<AccessCandidate>>, ActualError> {
    let file_id = query.file_id.as_deref();
    let file = administered_file(&state, &actor, file_id, file_denied()).await?;
    let users = list_access_candidates(&state.db, &file).await;
    let users = users.map_err(query_error)?.into_iter();
    let candidates = users.map(|(user, has_access)| AccessCandidate {
        owner: u8::from(user.id == file.owner_id),
        user_id: user.id,
        user_name: user.user_name,
        display_name: user.display_name,
        have_access: u8::from(has_access),
    });
    Ok(Json(candidates.collect()))
}
