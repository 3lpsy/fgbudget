use fgbudget_auth::{Actor, Sessions, Via};
use fgbudget_wire_meta::{ApiError, ResponseData};

/// Ends the session the request came with. A key is not a session: it is revoked, not signed
/// out, so one asking is refused.
pub async fn handle(sessions: &Sessions, actor: &Actor) -> Result<ResponseData<()>, ApiError> {
    let Via::Session { token_hash, .. } = &actor.via else {
        return Err(ApiError::unauthorized(
            "An API key has no session to end; revoke the key instead",
        ));
    };
    sessions.end(token_hash).await?;
    tracing::info!("session ended");
    Ok(ResponseData::from_data(()))
}
