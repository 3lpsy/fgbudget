use fgbudget_auth::Actor;
use fgbudget_guards::ensure_session;
use fgbudget_orm::api_key;
use fgbudget_wire::ApiKeyData;
use fgbudget_wire_meta::ApiError;

/// A stored key as the API shows it: everything but the hash.
pub(crate) fn api_key_data(key: api_key::Model) -> ApiKeyData {
    ApiKeyData {
        id: key.id,
        name: key.name,
        prefix: key.prefix,
        read_only: key.read_only,
        created_at: key.created_at.timestamp(),
        last_used_at: key.last_used_at.map(|at| at.timestamp()),
        revoked_at: key.revoked_at.map(|at| at.timestamp()),
    }
}

/// Ensures a person is asking: a key can neither mint keys nor revoke them, so a leaked key
/// cannot replace itself or lock its user's other tools out.
pub(crate) fn ensure_signed_in(actor: &Actor) -> Result<(), ApiError> {
    ensure_session(actor)
        .map_err(|_| ApiError::unauthorized("Sign in to manage API keys; a key cannot"))
}
