use axum::Json;
use fgbudget_actual_wire::{OkReply, Validated};
use fgbudget_extractors::Actor;

/// `GET /account/validate`: who the caller's token is. The user is read with the token, so one
/// deleted since is already refused as an unknown token. Unverified against a client.
pub async fn get(Actor(actor): Actor) -> Json<OkReply<Validated>> {
    Json(OkReply::new(Validated {
        validated: true,
        login_method: actor.auth_method().as_str().to_owned(),
        user_name: actor.user_name,
        permission: actor.role.as_str().to_owned(),
        user_id: actor.user_id,
        display_name: actor.display_name,
        // Upstream's server preferences: fgbudget keeps none yet.
        prefs: serde_json::Map::new(),
    }))
}
