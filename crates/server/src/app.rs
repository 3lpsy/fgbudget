use std::path::PathBuf;

use axum::Router;
use axum::http::header::CONTENT_TYPE;
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::IntoResponse;
use axum::routing::get;
use fgbudget_handlers::AppState;

use crate::assets::{UiDir, fallback, policy, security_headers};

async fn agent_guide() -> impl IntoResponse {
    (
        [(CONTENT_TYPE, "text/markdown; charset=utf-8")],
        include_str!("assets/llms.txt"),
    )
}

/// The whole application: the routes, the web UI as their fallback, and the headers every
/// response carries. Built without a socket, so tests can drive it.
pub fn app(state: AppState, ui_dir: Option<PathBuf>) -> Router {
    // Only a monitoring site widens the policy, and only by that one origin.
    let rum_origin = state
        .observe
        .rum
        .as_ref()
        .and_then(|rum| rum.connect_origin());
    let is_on_disk = ui_dir.is_some();
    let files = Router::new()
        .route("/llms.txt", get(agent_guide))
        .fallback(fallback)
        .with_state(UiDir(ui_dir));
    // A bundle on disk is compressed as it is sent; the embedded one is compressed once.
    let files = if is_on_disk {
        fgbudget_router::compressed(files, &state.http)
    } else {
        files
    };
    files
        .merge(fgbudget_router::router(state))
        // The routes catch their own panics; this one covers the fallback.
        .layer(from_fn(fgbudget_router::catch_panics))
        .layer(from_fn_with_state(
            policy(rum_origin.as_deref()),
            security_headers,
        ))
}
