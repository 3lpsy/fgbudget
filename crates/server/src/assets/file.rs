use axum::body::Bytes;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_ENCODING, CONTENT_TYPE, ETAG, IF_NONE_MATCH, VARY,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};

use super::encoding::Encoding;

/// Extensions a bundle holds. A path ending in one names a file; any other is a client route.
const EXTENSIONS: &[(&str, &str)] = &[
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript"),
    ("css", "text/css"),
    // Streaming instantiation refuses any other type.
    ("wasm", "application/wasm"),
    ("json", "application/json"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("ico", "image/x-icon"),
    ("woff2", "font/woff2"),
    ("txt", "text/plain; charset=utf-8"),
];

fn content_type(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit('/').next()?.rsplit_once('.')?;
    EXTENSIONS
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, content_type)| *content_type)
}

/// Whether the path names a bundle file. A plain dot test would take a dotted client route for
/// one, so only a known extension counts.
pub(super) fn is_file_path(path: &str) -> bool {
    content_type(path).is_some()
}

/// Whether a file of this name is text worth compressing. Images and fonts already are.
pub(super) fn is_compressible(path: &str) -> bool {
    content_type(path).is_some_and(fgbudget_router::is_compressible_type)
}

/// A validator for a file's bytes: half a SHA-256, which no two builds of a file share.
pub(super) fn content_tag(bytes: &[u8]) -> String {
    let mut tag = hex::encode(Sha256::digest(bytes));
    tag.truncate(32);
    tag
}

/// One file as it is about to be sent.
pub(super) struct Sent<'a> {
    pub path: &'a str,
    pub body: Bytes,
    /// `content_tag` of the plain file.
    pub tag: &'a str,
    /// The coding `body` is in, when it is not the plain file.
    pub encoding: Option<Encoding>,
    /// A weak validator: the body may still be compressed on its way out.
    pub is_weak: bool,
}

/// Whether the request already holds this validator. The comparison is the weak one, as
/// `If-None-Match` asks.
fn is_held(headers: &HeaderMap, etag: &str) -> bool {
    let opaque = |tag: &str| tag.trim().trim_start_matches("W/").to_owned();
    let ours = opaque(etag);
    headers
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|theirs| theirs.trim() == "*" || opaque(theirs) == ours)
}

/// Serves one file. File names are stable across builds, so a browser must always ask again
/// (`no-cache`, never a lifetime), and the validator lets the answer be a bodiless 304.
pub(super) fn file_response(request: &HeaderMap, sent: Sent<'_>) -> Response {
    let suffix = sent.encoding.map_or("", Encoding::suffix);
    let weak = if sent.is_weak { "W/" } else { "" };
    let etag = format!("{weak}\"{}{suffix}\"", sent.tag);
    let mut headers = HeaderMap::new();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    if let Ok(value) = HeaderValue::from_str(&etag) {
        headers.insert(ETAG, value);
    }
    if is_compressible(sent.path) {
        headers.insert(VARY, HeaderValue::from_static("accept-encoding"));
    }
    if is_held(request, &etag) {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    let content_type = content_type(sent.path).unwrap_or("application/octet-stream");
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Some(encoding) = sent.encoding {
        headers.insert(CONTENT_ENCODING, HeaderValue::from_static(encoding.token()));
    }
    (headers, sent.body).into_response()
}
