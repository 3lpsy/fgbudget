use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::{OkReply, UserId, UserRequest};
use fgbudget_extractors::{Actor, ActualError, ActualJson};
use fgbudget_guards::ensure_admin;
use fgbudget_handlers::AppState;
use fgbudget_queries::{NewUser, QueryError, insert_user};

use super::input::{already_exists, user_input};
use crate::error::{forbidden, query_error};

/// `POST /admin/users`, admin. Creates a user who may then sign in under `manual` creation.
/// The chosen role is stored, which upstream forgets to do.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<UserRequest>,
) -> Result<Json<OkReply<UserId>>, ActualError> {
    ensure_admin(&actor).map_err(|_| forbidden("permission-not-found"))?;
    let input = user_input(request)?;
    let new = NewUser {
        user_name: input.user_name.clone(),
        display_name: input.display_name,
        role: input.role,
        enabled: input.enabled,
        is_owner: false,
    };
    let user = insert_user(&state.db, new)
        .await
        .map_err(|error| match error {
            QueryError::Exists => already_exists(&input.user_name),
            other => query_error(other),
        })?;
    tracing::info!(created_user_id = %user.id, role = user.role.as_str(), "user created");
    Ok(Json(OkReply::new(UserId { id: user.id })))
}
