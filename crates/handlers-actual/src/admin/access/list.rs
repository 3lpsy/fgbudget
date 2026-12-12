use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{FileQuery, UserAccess};
use fgbudget_extractors::{Actor, ActualError, ActualQuery};
use fgbudget_handlers::AppState;
use fgbudget_queries::list_file_access;

use crate::admin::file::administered_file;
use crate::error::{forbidden, query_error};

/// `GET /admin/access?fileId=`: the users a file was given to, as a bare array, for its owner
/// or an admin. The one access route whose refusal is a 403.
pub async fn get(
    State(state): State<AppState>,
    actor: Actor,
    ActualQuery(query): ActualQuery<FileQuery>,
) -> Result<Json<Vec<UserAccess>>, ActualError> {
    let denied = forbidden("permission-not-found");
    let file = administered_file(&state, &actor, query.file_id.as_deref(), denied).await?;
    let users = list_file_access(&state.db, &file.id).await;
    let users = users
        .map_err(query_error)?
        .into_iter()
        .map(|user| UserAccess {
            user_id: user.id,
            user_name: user.user_name,
            owner: file.owner_id.clone(),
            display_name: user.display_name,
        });
    Ok(Json(users.collect()))
}
