use axum::Json;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use fgbudget_config::{McpConsent, McpOAuth};
use fgbudget_handlers::AppState;
use fgbudget_mcp_grants::ConsentServer;
use serde_json::json;

const COOKIE: &str = "__Host-fgbudget-mcp";
pub struct Context<'a> {
    pub server: &'a ConsentServer,
    pub config: &'a McpConsent,
    pub oauth: &'a McpOAuth,
    pub origin: String,
    pub resource: String,
}
pub fn context(state: &AppState) -> Option<Context<'_>> {
    let (provider, oauth, resource) = crate::metadata::resource(state)?;
    Some(Context {
        server: state.mcp.consent.as_ref()?,
        config: state.mcp.settings.consent.as_ref()?,
        oauth,
        origin: provider.public_url.origin(),
        resource,
    })
}
pub fn error(status: StatusCode, code: &str) -> Response {
    secure((status, Json(json!({"error":code}))).into_response())
}
const POLICY: &str = "default-src 'none'; style-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

pub fn consent_page(body: String, callback: &str) -> Response {
    let Ok(url) = url::Url::parse(callback) else {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let policy = POLICY.replace(
        "form-action 'self';",
        &format!("form-action 'self' {};", url.origin().ascii_serialization()),
    );
    let Ok(value) = HeaderValue::from_str(&policy) else {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let mut page = secure(axum::response::Html(body).into_response());
    page.headers_mut()
        .insert(header::CONTENT_SECURITY_POLICY, value);
    page.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    page
}

pub fn secure(mut response: Response) -> Response {
    for (name, value) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("content-security-policy", POLICY),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}
pub fn redirect(target: &str) -> Response {
    let Ok(target) = HeaderValue::from_str(target) else {
        return error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    secure((StatusCode::SEE_OTHER, [(header::LOCATION, target)]).into_response())
}
pub fn bind(response: &mut Response, state: &str, browser: &str) {
    if let Ok(cookie) = HeaderValue::from_str(&format!(
        "{COOKIE}={state}.{browser}; Secure; HttpOnly; SameSite=Lax; Path=/; Max-Age=600"
    )) {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
}
pub fn clear(response: &mut Response) {
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_static(
            "__Host-fgbudget-mcp=; Secure; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
        ),
    );
}
pub fn binding(headers: &HeaderMap) -> Option<(&str, &str)> {
    let mut cookies = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|s| s.trim().split_once('='))
        .filter(|(name, _)| *name == COOKIE);
    let (_, value) = cookies.next()?;
    if cookies.next().is_some() {
        return None;
    }
    let (state, browser) = value.split_once('.')?;
    [state, browser]
        .iter()
        .all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some((state, browser))
}
