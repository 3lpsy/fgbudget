use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header::WWW_AUTHENTICATE};
use axum::response::{IntoResponse, Response};
use fgbudget_config::McpOAuth;
use fgbudget_handlers::{AppState, OpenIdSignIn};
use fgbudget_oidc::resource_scopes;
use fgbudget_wire_meta::ApiError;
use serde_json::json;

use crate::{MCP_PATH, refused};

pub const METADATA: &str = "/.well-known/oauth-protected-resource/mcp";

pub(crate) fn resource(state: &AppState) -> Option<(&OpenIdSignIn, &McpOAuth, String)> {
    if !state.mcp.settings.enabled {
        return None;
    }
    let settings = state.mcp.settings.oauth.as_ref()?;
    let provider = state.sign_in.openid.as_ref()?;
    Some((
        provider,
        settings,
        format!("{}{MCP_PATH}", provider.public_url.origin()),
    ))
}

pub(crate) async fn metadata(State(state): State<AppState>) -> Response {
    let Some((provider, settings, uri)) = resource(&state) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if state.mcp.settings.consent.is_some() {
        if state.mcp.consent.is_none() {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        return Json(json!({"resource":uri,"authorization_servers":[provider.public_url.origin()],"bearer_methods_supported":["header"],"scopes_supported":local_scopes(&state)})).into_response();
    }
    let Some(issuer) = provider.client.resource_issuer() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(json!({
        "resource": uri,
        "authorization_servers": [issuer],
        "bearer_methods_supported": ["header"],
        "scopes_supported": resource_scopes(settings.zitadel_project_id.as_deref(), state.mcp.settings.allow_proposals),
    })).into_response()
}

pub(crate) fn challenge(state: &AppState, error: &ApiError, insufficient: bool) -> Box<Response> {
    let mut response = refused(error);
    if let Some((provider, settings, _)) = resource(state)
        && (response.status() == StatusCode::UNAUTHORIZED || insufficient)
    {
        let scopes = if state.mcp.settings.consent.is_some() {
            local_scopes(state).join(" ")
        } else {
            resource_scopes(settings.zitadel_project_id.as_deref(), false).join(" ")
        };
        let detail = if insufficient {
            ", error=\"insufficient_scope\""
        } else {
            ""
        };
        let value = format!(
            "Bearer resource_metadata=\"{}{METADATA}\", scope=\"{scopes}\"{detail}",
            provider.public_url.origin()
        );
        if let Ok(value) = HeaderValue::from_str(&value) {
            response.headers_mut().insert(WWW_AUTHENTICATE, value);
        }
    }
    Box::new(response)
}

fn local_scopes(state: &AppState) -> Vec<&'static str> {
    let mut scopes = vec![fgbudget_mcp_grants::READ, "offline_access"];
    if state.mcp.settings.allow_writes {
        scopes.push(fgbudget_mcp_grants::WRITE);
    }
    scopes
}
