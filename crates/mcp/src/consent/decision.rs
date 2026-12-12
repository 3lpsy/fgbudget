use super::common::{binding, clear, consent_page, context, error, redirect};
use super::page::Choices;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use chrono::Utc;
use fgbudget_handlers::AppState;
use fgbudget_mcp_grants::{ConsentAccess, authorize, is_grant_days};
use serde::Deserialize;

pub async fn show(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    let invalid = || error(StatusCode::BAD_REQUEST, "invalid_request");
    let Some((handle, browser)) = binding(&headers) else {
        return invalid();
    };
    let Some((request, identity)) = ctx.server.inspect(handle, browser) else {
        return invalid();
    };
    let switches = &state.mcp.settings;
    // Only what `decide` and `authorize` would grant this person; they check it again.
    let choices = Choices {
        propose: switches.allow_proposals && identity.rights.may_propose,
        write: switches.allow_writes && request.is_write_asked() && identity.rights.may_write,
    };
    let client = if request.client_id == ctx.config.cli_id {
        fgbudget_mcp_grants::CLIENT_NAME
    } else {
        // Registered client IDs contain only letters, digits, dots, dashes and underscores.
        &request.client_id
    };
    consent_page(
        super::page::render(choices, handle, client),
        &request.redirect_uri,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    csrf: String,
    decision: String,
    access: Option<String>,
    days: Option<u16>,
}
pub async fn decide(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<Decision>,
) -> Response {
    let Some(ctx) = context(&state) else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    let invalid = || error(StatusCode::BAD_REQUEST, "invalid_request");
    let Some((handle, browser)) = binding(&headers) else {
        return invalid();
    };
    if input.csrf != handle
        || headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(ctx.origin.as_str())
    {
        return error(StatusCode::FORBIDDEN, "access_denied");
    }
    let Some(flow) = ctx.server.take(handle, browser) else {
        return invalid();
    };
    let Some(identity) = flow.identity else {
        return invalid();
    };
    let redirect_to = match input.decision.as_str() {
        "deny" => flow.request.redirect(&ctx.origin, "error", "access_denied"),
        "authorize" => {
            let Some(days) = input.days.filter(|days| is_grant_days(*days)) else {
                return invalid();
            };
            let switches = &state.mcp.settings;
            let access = match input.access.as_deref() {
                Some("read") => ConsentAccess::Read,
                Some("propose") if switches.allow_proposals => ConsentAccess::Propose,
                Some("write") if switches.allow_writes => ConsentAccess::Transactions,
                Some("budget_write") if switches.allow_writes => ConsentAccess::Budget,
                _ => return invalid(),
            };
            let Ok(code) = authorize(
                &state.db,
                &flow.request,
                &identity,
                access,
                days,
                Utc::now(),
            )
            .await
            else {
                return error(StatusCode::FORBIDDEN, "access_denied");
            };
            flow.request.redirect(&ctx.origin, "code", &code)
        }
        _ => return invalid(),
    };
    let Some(url) = redirect_to else {
        return invalid();
    };
    let mut response = redirect(url.as_str());
    clear(&mut response);
    response
}
