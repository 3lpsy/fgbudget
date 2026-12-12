use std::path::{Path, PathBuf};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::ALLOW;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};

use super::bundle;
use super::file::{Sent, content_tag, file_response, is_file_path};

const INDEX: &str = "index.html";
const NO_UI_HINT: &str = "This build embeds no web UI. Build one with `just cargo-ui-build` and \
     rebuild the server, or set `--ui-dir` to a built bundle.";

/// The `ui_dir` setting: when set, the web UI is read from this directory on every request.
#[derive(Clone)]
pub(crate) struct UiDir(pub Option<PathBuf>);

/// Everything no route matched: the web UI's files, and its page for client routes.
pub(crate) async fn fallback(
    State(UiDir(ui_dir)): State<UiDir>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    if !matches!(method, Method::GET | Method::HEAD) {
        let allow = [(ALLOW, HeaderValue::from_static("GET, HEAD"))];
        return (StatusCode::METHOD_NOT_ALLOWED, allow).into_response();
    }
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { INDEX } else { path };
    match ui_dir {
        Some(root) => from_disk(&root, path, &headers).await,
        None => from_bundle(path, &headers),
    }
}

fn from_bundle(path: &str, request: &HeaderMap) -> Response {
    if !bundle::is_embedded(INDEX) {
        return (StatusCode::SERVICE_UNAVAILABLE, NO_UI_HINT).into_response();
    }
    let path = match (bundle::is_embedded(path), is_file_path(path)) {
        (true, _) => path,
        (false, true) => return StatusCode::NOT_FOUND.into_response(),
        (false, false) => INDEX,
    };
    bundle::respond(path, request).unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

/// A file read from the `ui_dir`. Its validator is weak: the bytes are hashed as read, and the
/// answer may be compressed on its way out.
fn disk_response(path: &str, contents: Vec<u8>, request: &HeaderMap) -> Response {
    let tag = content_tag(&contents);
    let sent = Sent {
        path,
        tag: &tag,
        body: Bytes::from(contents),
        encoding: None,
        is_weak: true,
    };
    file_response(request, sent)
}

async fn from_disk(root: &Path, path: &str, request: &HeaderMap) -> Response {
    if let Some(contents) = read_within(root, path).await {
        return disk_response(path, contents, request);
    }
    let Some(index) = read_within(root, INDEX).await else {
        return (StatusCode::SERVICE_UNAVAILABLE, NO_UI_HINT).into_response();
    };
    if is_file_path(path) {
        StatusCode::NOT_FOUND.into_response()
    } else {
        disk_response(INDEX, index, request)
    }
}

/// Reads a file under `root`. A `..` segment is refused outright, and a link that resolves
/// outside the root is not followed.
async fn read_within(root: &Path, path: &str) -> Option<Vec<u8>> {
    if path.split(['/', '\\']).any(|segment| segment == "..") {
        tracing::warn!("a web UI request tried to leave the ui_dir; refused");
        return None;
    }
    let root = tokio::fs::canonicalize(root).await.ok()?;
    let file = tokio::fs::canonicalize(root.join(path)).await.ok()?;
    if !file.starts_with(&root) {
        return None;
    }
    tokio::fs::read(file).await.ok()
}
