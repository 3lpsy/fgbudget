use std::net::IpAddr;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use fgbudget_actual_wire::{LoginRedirect, LoginRequest, OkReply};
use fgbudget_extractors::{ActualError, ActualJson, ClientAddress};
use fgbudget_handlers::AppState;

use crate::error::bad_request;
use crate::openid::{BeginError, begin};
use crate::rate_limit::limited;

/// Upstream's reason for a return URL it will not send a token to, spelled as it sends it.
pub(crate) const INVALID_REDIRECT: &str = "Invalid redirect URL";

/// `POST /account/login`. Public, rate limited. Whatever `loginMethod` asks for, the method is
/// OpenID, as on an upstream server with no other. Answers the provider's sign-in URL under
/// `data.returnUrl`, which the client opens in a browser. Unverified against a client.
pub async fn post(
    State(state): State<AppState>,
    ClientAddress(client): ClientAddress,
    ActualJson(request): ActualJson<LoginRequest>,
) -> Result<Json<OkReply<LoginRedirect>>, ActualError> {
    limited(
        &state.sign_in.limiter,
        client,
        start(&state, client, request),
    )
    .await
}

async fn start(
    state: &AppState,
    client: IpAddr,
    request: LoginRequest,
) -> Result<Json<OkReply<LoginRedirect>>, ActualError> {
    let return_url = request.return_url.unwrap_or_default();
    let begun = begin(state, client, Some(&return_url)).await;
    let url = begun.map_err(|error| match error {
        BeginError::NotConfigured => bad_request("openid-not-configured"),
        BeginError::InvalidReturnUrl => bad_request(INVALID_REDIRECT),
        BeginError::Provider => bad_request("openid-setup-failed"),
        BeginError::RateLimited => {
            ActualError::new(StatusCode::TOO_MANY_REQUESTS, "too-many-requests")
        }
        BeginError::Internal => {
            ActualError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal-error")
        }
    })?;
    Ok(Json(OkReply::new(LoginRedirect { return_url: url })))
}
