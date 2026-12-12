use fgbudget_actual_wire::{Empty, OkReply};
use fgbudget_extractors::{Actor, ActualError};
use fgbudget_guards::ensure_admin;

use crate::error::forbidden;

/// `POST /account/change-password`. There are no passwords: an admin gets what upstream tells
/// a session that did not sign in with one, anyone else upstream's permission refusal.
pub async fn post(actor: Actor) -> Result<axum::Json<OkReply<Empty>>, ActualError> {
    ensure_admin(&actor).map_err(|_| forbidden("permission-not-found"))?;
    Err(forbidden("password-auth-not-active"))
}
