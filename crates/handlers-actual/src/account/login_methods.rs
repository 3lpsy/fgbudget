use axum::Json;
use fgbudget_actual_wire::{LoginMethod, LoginMethodsReply};

/// `GET /account/login-methods`. Public. OpenID is the one method. Unverified against a client.
pub async fn get() -> Json<LoginMethodsReply> {
    Json(LoginMethodsReply {
        status: "ok".to_owned(),
        methods: vec![LoginMethod::openid()],
    })
}
