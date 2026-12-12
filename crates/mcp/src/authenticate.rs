use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts, Request};
use axum::http::header::AUTHORIZATION;
use axum::response::Response;
use chrono::Utc;
use fgbudget_api_keys::is_api_key;
use fgbudget_auth::{Actor, Via};
use fgbudget_extractors::{Refusal, bearer_credential, identify_key};
use fgbudget_handlers::AppState;
use fgbudget_oidc::OidcError;
use fgbudget_queries::find_user_by_name;
use fgbudget_wire_meta::ApiError;

use crate::metadata::{challenge, resource};
fn reject(error: &ApiError) -> Box<Response> {
    Box::new(crate::refused(error))
}

pub async fn authenticate(state: &AppState, request: Request) -> Result<Request, Box<Response>> {
    let headers = request.headers();
    if !state.session_cookie.is_same_origin(headers) {
        return Err(reject(&ApiError::unauthorized(
            "This origin may not call the MCP endpoint",
        )));
    }
    let unknown = || challenge(state, &Refusal::Unknown.into_api(), false);
    let token = bearer_credential(headers);
    if headers.contains_key("x-api-key") || token.is_some_and(is_api_key) {
        if headers.contains_key("x-api-key") && headers.contains_key(AUTHORIZATION) {
            return Err(unknown());
        }
        return identify_key(&state.authenticator, request)
            .await
            .map_err(|e| challenge(state, &e.into_api(), false));
    }
    let (mut parts, body) = request.into_parts();
    let Ok(ConnectInfo(peer)) =
        ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await
    else {
        return Err(reject(&Refusal::Internal.into_api()));
    };
    let (provider, settings, uri) = resource(state).ok_or_else(unknown)?;
    let token = bearer_credential(&parts.headers)
        .filter(|s| is_external_token(s))
        .ok_or_else(unknown)?;
    let ip = state
        .authenticator
        .client_address(&parts.headers, peer.ip());
    let limiter = &state.mcp.oauth_failures;
    if limiter.is_limited(ip, Utc::now().timestamp()) {
        return Err(reject(&ApiError::rate_limited(
            "Too many authentication failures from this address",
        )));
    }
    if state.mcp.settings.consent.is_none()
        && ["fgma_", "fgmr_", "fgmc_"]
            .iter()
            .any(|prefix| token.starts_with(prefix))
    {
        return Err(unknown());
    }
    let stored = if state.mcp.settings.consent.is_some() {
        Some(
            fgbudget_mcp_grants::Presented::load(&state.db, token, "access", Utc::now())
                .await
                .map_err(|_| {
                    limiter.record(ip, Utc::now().timestamp());
                    unknown()
                })?,
        )
    } else {
        None
    };
    let proof = stored
        .as_ref()
        .map(|r| r.open())
        .transpose()
        .map_err(|_| unknown())?;
    let verifier = if stored.is_some() {
        &state.mcp.consent.as_ref().ok_or_else(unknown)?.upstream
    } else {
        &provider.client
    };
    let grant = match verifier
        .inspect_resource(
            proof.as_deref().unwrap_or(token),
            &uri,
            settings.zitadel_project_id.as_deref(),
        )
        .await
    {
        Ok(grant) => grant,
        Err(OidcError::InsufficientScope) => {
            return Err(challenge(
                state,
                &ApiError::unauthorized("This token lacks the budget read scope"),
                true,
            ));
        }
        Err(OidcError::NotBearer | OidcError::NoIdentity) => {
            limiter.record(ip, Utc::now().timestamp());
            return Err(unknown());
        }
        Err(_) => {
            return Err(reject(&ApiError::unavailable(
                "The authorization server could not verify this token",
            )));
        }
    };
    let user = find_user_by_name(&state.db, &grant.identity)
        .await
        .map_err(|_| reject(&Refusal::Internal.into_api()))?;
    let Some(user) = user.filter(|u| u.enabled) else {
        limiter.record(ip, Utc::now().timestamp());
        return Err(unknown());
    };
    let via = if stored.is_some() {
        // Revocation and expiry can happen during upstream I/O.
        let local = fgbudget_mcp_grants::Presented::load(&state.db, token, "access", Utc::now())
            .await
            .map_err(|_| unknown())?
            .grant;
        if local.resource != uri
            || local.subject != grant.subject
            || local.user_id != user.id
            || local.expires_at <= Utc::now()
            || state.mcp.settings.consent.as_ref().is_none_or(|c| {
                !fgbudget_mcp_grants::is_registered_redirect(
                    c,
                    &local.client_id,
                    &local.redirect_uri,
                    &uri,
                )
            })
        {
            return Err(unknown());
        }
        let switches = &state.mcp.settings;
        Via::McpGrant {
            grant_id: local.id,
            budget_writes: local.budget_writes,
            may_write: local.may_write && grant.may_write && switches.allow_writes,
            may_propose: local.may_propose && grant.may_propose && switches.allow_proposals,
        }
    } else {
        Via::OAuth {
            read_only: !grant.may_propose,
        }
    };
    parts.extensions.insert(Actor::new(user, via));
    Ok(Request::from_parts(parts, body))
}

// Local session tokens must never leave the server. RFC 6750 bounds the remaining alphabet.
fn is_external_token(s: &str) -> bool {
    let token = s.trim_end_matches('=');
    !token.is_empty()
        && s.len() <= 8192
        && !(s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/".contains(&b))
}
