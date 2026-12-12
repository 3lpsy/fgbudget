use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{OkReply, UserId, UserRequest};
use fgbudget_extractors::{Actor, ActualError, ActualJson};
use fgbudget_guards::ensure_admin;
use fgbudget_handlers::AppState;
use fgbudget_orm::user::Role;
use fgbudget_queries::{QueryError, UserEdit, find_user, update_user};

use super::input::{already_exists, user_input};
use crate::error::{forbidden, query_error, refused};

/// `PATCH /admin/users`, admin. Disabling a user ends their sessions. The owner stays an
/// enabled admin: with no password and no bootstrap, nothing else could let an admin back in.
pub async fn patch(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<UserRequest>,
) -> Result<Json<OkReply<UserId>>, ActualError> {
    ensure_admin(&actor).map_err(|_| forbidden("permission-not-found"))?;
    let input = user_input(request)?;
    let missing = || {
        let details = format!("Cannot find user {} to update", input.user_name);
        refused("cannot-find-user-to-update", details)
    };
    let id = input.id.clone().unwrap_or_default();
    let target = find_user(&state.db, &id).await.map_err(query_error)?;
    let target = target.ok_or_else(missing)?;
    if target.is_owner && (input.role != Role::Admin || !input.enabled) {
        let details = "The server owner stays an enabled admin";
        return Err(refused("owner-cant-be-changed", details));
    }
    let edit = UserEdit {
        id: target.id,
        user_name: input.user_name.clone(),
        display_name: input.display_name.clone(),
        role: input.role,
        enabled: input.enabled,
    };
    let updated = update_user(&state.db, edit)
        .await
        .map_err(|error| match error {
            QueryError::Exists => already_exists(&input.user_name),
            other => query_error(other),
        })?;
    let user = updated.ok_or_else(missing)?;
    tracing::info!(updated_user_id = %user.id, enabled = user.enabled, "user updated");
    Ok(Json(OkReply::new(UserId { id: user.id })))
}
