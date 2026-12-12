use axum::Json;
use fgbudget_actual_wire::{LOGIN_METHOD_OPENID, LoginMethod, NeedsBootstrap, OkReply};

/// `GET /account/needs-bootstrap`. Public. fgbudget is set up by its configuration, so it
/// always answers what an upstream server with OpenID as its only method does: nothing to
/// bootstrap, sign in with OpenID. Unverified against a client.
pub async fn get() -> Json<OkReply<NeedsBootstrap>> {
    Json(OkReply::new(NeedsBootstrap {
        bootstrapped: true,
        login_method: LOGIN_METHOD_OPENID.to_owned(),
        available_login_methods: vec![LoginMethod::openid()],
        multiuser: true,
    }))
}
