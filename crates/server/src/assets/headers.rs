use axum::extract::{Request, State};
use axum::http::HeaderValue;
use axum::http::header::{CONTENT_SECURITY_POLICY, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS};
use axum::middleware::Next;
use axum::response::Response;

/// Same-origin code and connections only. `'wasm-unsafe-eval'` lets the UI's WebAssembly compile.
/// Nothing may frame the page, so a click cannot be borrowed.
pub(super) const POLICY: &str = "default-src 'self'; \
     script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data:; \
     connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; \
     frame-ancestors 'none'";

/// Built once at startup. A monitoring site joins `connect-src`; without one the policy is
/// unchanged. An origin no header can carry is dropped, never sent half-written.
pub(crate) fn policy(rum_origin: Option<&str>) -> HeaderValue {
    rum_origin
        .and_then(|origin| HeaderValue::from_str(&with_rum_origin(origin)).ok())
        .unwrap_or_else(|| HeaderValue::from_static(POLICY))
}

pub(super) fn with_rum_origin(origin: &str) -> String {
    POLICY.replacen(
        "connect-src 'self';",
        &format!("connect-src 'self' {origin};"),
        1,
    )
}

/// Adds the headers every response carries.
pub(crate) async fn security_headers(
    State(policy): State<HeaderValue>,
    request: Request,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers
        .entry(REFERRER_POLICY)
        .or_insert(HeaderValue::from_static("no-referrer"));
    // Consent returns to a registered loopback origin; attachments use an isolated sandbox.
    headers.entry(CONTENT_SECURITY_POLICY).or_insert(policy);
    response
}
