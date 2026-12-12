use fgbudget_extractors::{Actor, ActualError};
use fgbudget_guards::ensure_admin;

use crate::error::forbidden;

/// `POST /openid/enable` and `POST /openid/disable`. The provider is set by the server's
/// configuration and cannot be changed over HTTP: an admin is told so, anyone else gets
/// upstream's permission refusal.
pub async fn post(actor: Actor) -> ActualError {
    match ensure_admin(&actor) {
        Ok(()) => forbidden("openid-set-by-configuration"),
        Err(_) => forbidden("permission-not-found"),
    }
}
