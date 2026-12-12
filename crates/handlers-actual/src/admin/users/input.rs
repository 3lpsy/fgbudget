use fgbudget_actual_wire::UserRequest;
use fgbudget_extractors::ActualError;
use fgbudget_orm::user::Role;

use crate::error::refused;

/// A user request with what upstream insists on: a name and one of the two roles.
pub(crate) struct UserInput {
    pub id: Option<String>,
    pub user_name: String,
    pub display_name: Option<String>,
    pub role: Role,
    pub enabled: bool,
}

/// Upstream's checks in upstream's order, each with its reason and sentence.
pub(crate) fn user_input(request: UserRequest) -> Result<UserInput, ActualError> {
    let user_name = request.user_name.unwrap_or_default();
    if user_name.is_empty() {
        return Err(refused("user-cant-be-empty", "Username cannot be empty"));
    }
    let role = request.role.unwrap_or_default();
    if role.is_empty() {
        return Err(refused("role-cant-be-empty", "Role cannot be empty"));
    }
    let Some(role) = Role::parse(&role) else {
        return Err(refused(
            "role-does-not-exists",
            "Selected role does not exist",
        ));
    };
    Ok(UserInput {
        id: request.id,
        user_name,
        display_name: request.display_name,
        role,
        enabled: request.enabled,
    })
}

pub(crate) fn already_exists(user_name: &str) -> ActualError {
    refused(
        "user-already-exists",
        format!("User {user_name} already exists"),
    )
}
