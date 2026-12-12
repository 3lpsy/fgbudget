use axum::Router;
use axum::extract::Request;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{Extensions, HeaderMap, HeaderValue, StatusCode, Version};
use axum::middleware::Next;
use axum::response::Response;
use fgbudget_config::Http;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{Predicate, SizeAbove};

/// What is worth compressing: text. A budget file (a zip) and a sync answer (protobuf a
/// client reads byte for byte) are not in the list, nor is anything already compressed.
const COMPRESSIBLE: [&str; 7] = [
    "application/json",
    "application/wasm",
    "image/svg+xml",
    "text/css",
    "text/html",
    "text/javascript",
    "text/plain",
];

/// Whether a content type is one of the compressible ones, parameters aside.
pub fn is_compressible_type(content_type: &str) -> bool {
    let essence = content_type.split(';').next().unwrap_or_default().trim();
    COMPRESSIBLE
        .iter()
        .any(|known| essence.eq_ignore_ascii_case(known))
}

fn is_compressible(_: StatusCode, _: Version, headers: &HeaderMap, _: &Extensions) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(is_compressible_type)
}

/// Compresses the router's answers, gzip or brotli as the client accepts, when the settings
/// say so. An answer that already names an encoding passes as it is.
pub fn compressed<S>(router: Router<S>, http: &Http) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    if !http.compression {
        return router;
    }
    let judge: fn(StatusCode, Version, &HeaderMap, &Extensions) -> bool = is_compressible;
    let predicate = SizeAbove::new(http.compression_min_bytes).and(judge);
    router.layer(CompressionLayer::new().compress_when(predicate))
}

/// Marks every answer that did not choose otherwise `no-store`: it is one person's budget,
/// and no cache between the server and them may keep it.
pub(crate) async fn no_store(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .entry(CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    response
}
