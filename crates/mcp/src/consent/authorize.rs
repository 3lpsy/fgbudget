use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use fgbudget_extractors::ClientAddress;
use fgbudget_handlers::AppState;
use fgbudget_mcp_grants::{Authorization, AuthorizedIdentity};
use fgbudget_oidc::resource_scopes;
use serde::Deserialize;

use super::common::{bind, binding, context, error, redirect};

pub async fn authorize(
    State(state): State<AppState>,
    ClientAddress(client): ClientAddress,
    Query(request): Query<Authorization>,
) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    let writes = state.mcp.settings.allow_writes;
    if !request.is_valid(ctx.config, &ctx.resource, writes) {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    let project = ctx.oauth.zitadel_project_id.as_deref();
    // The propose role is asked for whenever proposals are allowed, so consent can offer them.
    let mut scopes = resource_scopes(project, state.mcp.settings.allow_proposals);
    if writes && request.is_write_asked() {
        scopes.push(
            if project.is_some() {
                "urn:zitadel:iam:org:project:role:fgbudget.write"
            } else {
                "fgbudget.write"
            }
            .into(),
        );
    }
    if request.is_refresh_asked() {
        scopes.push("offline_access".into());
    }
    if ctx.server.upstream.ensure_consent_provider().await.is_err() {
        return error(StatusCode::BAD_GATEWAY, "temporarily_unavailable");
    }
    let Some((handle, browser, verifier)) = ctx.server.start(request, client) else {
        return error(StatusCode::TOO_MANY_REQUESTS, "temporarily_unavailable");
    };
    let Ok(location) = ctx
        .server
        .upstream
        .scoped_authorization_url(&handle, &verifier, &scopes.join(" "), Some(&ctx.resource))
        .await
    else {
        let _ = ctx.server.take(&handle, &browser);
        return error(StatusCode::BAD_GATEWAY, "temporarily_unavailable");
    };
    let mut response = redirect(&location);
    bind(&mut response, &handle, &browser);
    response
}

#[derive(Deserialize)]
pub struct Callback {
    state: String,
    code: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}
pub async fn callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<Callback>,
) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    let invalid = || error(StatusCode::BAD_REQUEST, "invalid_request");
    let Some((handle, browser)) = binding(&headers) else {
        return invalid();
    };
    if query.state != handle {
        return invalid();
    }
    let Some(flow) = ctx.server.take(handle, browser) else {
        return invalid();
    };
    if flow.identity.is_some() {
        return invalid();
    }
    if query.error.is_some() {
        return flow
            .request
            .redirect(&ctx.origin, "error", "access_denied")
            .map_or_else(invalid, |url| redirect(url.as_str()));
    }
    let Some(code) = query.code.filter(|s| !s.is_empty() && s.len() <= 4096) else {
        return invalid();
    };
    let Ok(tokens) = ctx
        .server
        .upstream
        .redeem(&code, &flow.verifier, query.iss.as_deref())
        .await
    else {
        return invalid();
    };
    let Ok(rights) = ctx
        .server
        .upstream
        .inspect_resource(
            &tokens.access_token,
            &ctx.resource,
            ctx.oauth.zitadel_project_id.as_deref(),
        )
        .await
    else {
        return error(StatusCode::FORBIDDEN, "access_denied");
    };
    let Ok(Some(user)) = fgbudget_queries::find_user_by_name(&state.db, &rights.identity).await
    else {
        return error(StatusCode::FORBIDDEN, "access_denied");
    };
    if !user.enabled {
        return error(StatusCode::FORBIDDEN, "access_denied");
    }
    if ctx
        .server
        .identified(
            handle.into(),
            flow,
            AuthorizedIdentity {
                tokens,
                rights,
                user_id: user.id,
            },
        )
        .is_none()
    {
        return invalid();
    }
    redirect("/mcp/oauth/consent")
}
