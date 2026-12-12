use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, LOCATION};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration, Utc};
use fgbudget_actual_wire::CallbackQuery;
use fgbudget_auth::{Identity, admit, take_sign_in};
use fgbudget_extractors::{ActualError, ActualQuery};
use fgbudget_handlers::{AppState, OpenIdSignIn};
use fgbudget_oidc::{Grant, OidcError};

use crate::account::login::INVALID_REDIRECT;
use crate::error::{bad_request, internal, query_error};

/// Upstream's one reason for anything that goes wrong between the code and the session.
const GRANT_FAILED: &str = "openid-grant-failed";
const NO_IDENTITY: &str = "openid-grant-failed: no identification was found";
/// Where the client picks its token up, appended to the return URL as upstream appends it.
const CLIENT_CALLBACK: &str = "/openid-cb?token=";
/// A code or an issuer longer than this is not one.
const MAX_PARAMETER_BYTES: usize = 4096;

/// `GET /openid/callback`. Public: the provider sends the browser here. Finishes the code flow,
/// signs the user in and redirects to `<returnUrl>/openid-cb?token=<session token>`. Every
/// failure is a 400 with upstream's reason. Unverified against a client.
pub async fn get(
    State(state): State<AppState>,
    ActualQuery(query): ActualQuery<CallbackQuery>,
) -> Result<Response, ActualError> {
    let given = |value: Option<String>| {
        value.filter(|value| !value.is_empty() && value.len() <= MAX_PARAMETER_BYTES)
    };
    let code = given(query.code).ok_or_else(|| bad_request("missing-authorization-code"))?;
    let state_parameter = given(query.state).ok_or_else(|| bad_request("missing-state"))?;
    let Some(openid) = &state.sign_in.openid else {
        return Err(bad_request("openid-not-configured"));
    };
    let now = Utc::now();
    let pending = take_sign_in(&state.db, &state_parameter, now)
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| bad_request("invalid-or-expired-state"))?;

    let issuer = given(query.iss);
    let (identity, provider_end) = identify(
        openid,
        &code,
        &pending.code_verifier,
        issuer.as_deref(),
        now,
    )
    .await?;
    let mode = state.sign_in.user_creation_mode;
    let Some(user) = admit(&state.db, mode, identity)
        .await
        .map_err(query_error)?
    else {
        tracing::warn!("sign-in refused: the user is disabled, or unknown and not to be created");
        return Err(bad_request(GRANT_FAILED));
    };
    let sessions = &state.sign_in.sessions;
    let token = sessions
        .create(&user.id, provider_end, now)
        .await
        .map_err(|error| internal(&error))?;
    tracing::info!(user_id = %user.id, "signed in with OpenID");

    // Checked again, as upstream does, now that the token rides on it.
    let target = format!("{}{CLIENT_CALLBACK}{token}", pending.return_url);
    let location = HeaderValue::from_str(&target).ok();
    let location = location.filter(|_| openid.public_url.is_valid_return_url(&target));
    let location = location.ok_or_else(|| bad_request(INVALID_REDIRECT))?;
    // The URL carries the session token: nothing between here and the client may keep it.
    let headers = [(LOCATION, location), (CACHE_CONTROL, no_store())];
    Ok((StatusCode::FOUND, headers).into_response())
}

fn no_store() -> HeaderValue {
    HeaderValue::from_static("no-store")
}

/// Redeems the code and asks the provider who signed in, and when its access token ends.
async fn identify(
    openid: &OpenIdSignIn,
    code: &str,
    verifier: &str,
    issuer: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(Identity, Option<DateTime<Utc>>), ActualError> {
    let failed = |error: OidcError| {
        tracing::warn!(%error, "the OpenID grant failed");
        bad_request(match error {
            OidcError::NoIdentity => NO_IDENTITY,
            _ => GRANT_FAILED,
        })
    };
    let grant: Grant = openid
        .client
        .redeem(code, verifier, issuer)
        .await
        .map_err(failed)?;
    let info = openid.client.user_info(&grant).await.map_err(failed)?;
    let lifetime = grant
        .expires_in
        .and_then(|seconds| i64::try_from(seconds).ok());
    let provider_end =
        lifetime.and_then(|seconds| now.checked_add_signed(Duration::seconds(seconds)));
    let identity = Identity {
        user_name: info.identity,
        name: info.name,
        email: info.email,
    };
    Ok((identity, provider_end))
}
