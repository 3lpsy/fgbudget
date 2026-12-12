use super::common::{context, error, secure};
use axum::{
    Form, Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use fgbudget_handlers::AppState;
use fgbudget_mcp_grants::{ExchangeError, Presented, READ, Redemption, WRITE};
use serde::Deserialize;
use serde_json::json;

pub async fn metadata(State(state): State<AppState>) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    let mut scopes = vec![READ, "offline_access"];
    if state.mcp.settings.allow_writes {
        scopes.push(WRITE);
    }
    secure(Json(json!({"issuer":ctx.origin,"authorization_endpoint":format!("{}/mcp/oauth/authorize",ctx.origin),
        "token_endpoint":format!("{}/mcp/oauth/token",ctx.origin),"revocation_endpoint":format!("{}/mcp/oauth/revoke",ctx.origin),
        "response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],
        "token_endpoint_auth_methods_supported":["none"],"revocation_endpoint_auth_methods_supported":["none"],
        "scopes_supported":scopes,"code_challenge_methods_supported":["S256"],"authorization_response_iss_parameter_supported":true})).into_response())
}

#[derive(Deserialize)]
pub struct TokenForm {
    grant_type: String,
    client_id: String,
    code: Option<String>,
    code_verifier: Option<String>,
    redirect_uri: Option<String>,
    refresh_token: Option<String>,
    scope: Option<String>,
    resource: Option<String>,
    client_secret: Option<String>,
}
pub async fn token(State(state): State<AppState>, Form(input): Form<TokenForm>) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    if !ctx.config.is_public_client(&input.client_id) || input.client_secret.is_some() {
        return error(StatusCode::BAD_REQUEST, "invalid_client");
    }
    let (kind, token) = match input.grant_type.as_str() {
        "authorization_code" if input.refresh_token.is_none() => ("code", input.code.as_deref()),
        "refresh_token" if input.code.is_none() => ("refresh", input.refresh_token.as_deref()),
        "authorization_code" | "refresh_token" => {
            return error(StatusCode::BAD_REQUEST, "invalid_request");
        }
        _ => return error(StatusCode::BAD_REQUEST, "unsupported_grant_type"),
    };
    let Some(token) = token else {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let now = Utc::now();
    let result = async {
        let presented = Presented::load(&state.db, token, kind, now).await?;
        if presented.grant.resource != ctx.resource
            || !fgbudget_mcp_grants::is_registered_redirect(
                ctx.config,
                &presented.grant.client_id,
                &presented.grant.redirect_uri,
                &ctx.resource,
            )
            || input
                .scope
                .as_deref()
                .is_some_and(|s| s != presented.grant.scope)
        {
            return Err(ExchangeError::Invalid);
        }
        presented
            .redeem(
                &state.db,
                ctx.server,
                &Redemption {
                    client: &input.client_id,
                    resource: input.resource.as_deref(),
                    verifier: input.code_verifier.as_deref(),
                    redirect: input.redirect_uri.as_deref(),
                    project: ctx.oauth.zitadel_project_id.as_deref(),
                },
                now,
            )
            .await
    }
    .await;
    match result {
        Ok(tokens) => secure(Json(tokens).into_response()),
        Err(ExchangeError::Invalid) => error(StatusCode::BAD_REQUEST, "invalid_grant"),
        Err(ExchangeError::Internal) => {
            error(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable")
        }
    }
}

#[derive(Deserialize)]
pub struct Revocation {
    token: String,
    client_id: String,
}
pub async fn revoke(State(state): State<AppState>, Form(input): Form<Revocation>) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    if !ctx.config.is_public_client(&input.client_id) {
        return error(StatusCode::BAD_REQUEST, "invalid_client");
    }
    let now = Utc::now();
    let kind = if input.token.starts_with("fgmr_") {
        "refresh"
    } else {
        "access"
    };
    match Presented::load(&state.db, &input.token, kind, now).await {
        Ok(record) if record.grant.client_id == input.client_id => {
            if fgbudget_queries::revoke_mcp_grant(
                &state.db,
                &record.grant.user_id,
                &record.grant.id,
                now,
            )
            .await
            .is_err()
            {
                return error(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable");
            }
        }
        Err(ExchangeError::Internal) => {
            return error(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable");
        }
        _ => {}
    }
    secure(StatusCode::OK.into_response())
}
