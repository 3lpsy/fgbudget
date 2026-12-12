use fgbudget_auth::Actor;

/// The actor is known and may not do this. Each protocol words its own refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the actor may not do this")]
pub struct Denied;

/// Ensures the actor's role is `ADMIN`.
pub fn ensure_admin(actor: &Actor) -> Result<(), Denied> {
    if actor.is_admin() {
        Ok(())
    } else {
        Err(Denied)
    }
}

/// Ensures the request came with a session. An API key cannot mint or revoke keys, so a
/// leaked key cannot make itself permanent.
pub fn ensure_session(actor: &Actor) -> Result<(), Denied> {
    if actor.is_session() {
        Ok(())
    } else {
        Err(Denied)
    }
}
