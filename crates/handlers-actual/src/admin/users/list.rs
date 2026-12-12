use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::User;
use fgbudget_extractors::{Actor, ActualError};
use fgbudget_handlers::AppState;
use fgbudget_queries::list_users;

use crate::error::query_error;

/// `GET /admin/users/`: every user as a bare array, for any signed-in user. Upstream leaves the
/// admin check out on purpose: the ownership transfer of a non-admin needs the list.
pub async fn get(
    State(state): State<AppState>,
    _actor: Actor,
) -> Result<Json<Vec<User>>, ActualError> {
    let users = list_users(&state.db).await.map_err(query_error)?;
    let users = users.into_iter().map(|user| User {
        id: user.id,
        user_name: user.user_name,
        display_name: user.display_name,
        enabled: user.enabled,
        owner: user.is_owner,
        role: user.role.as_str().to_owned(),
    });
    Ok(Json(users.collect()))
}
