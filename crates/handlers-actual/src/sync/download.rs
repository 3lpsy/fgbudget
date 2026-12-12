use axum::extract::State;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use fgbudget_extractors::{Actor, TextError};
use fgbudget_handlers::AppState;

use super::file::{ensure_reader, existing, now_ms, reading};
use super::headers::{FILE_ID, Sent, sent};
use super::refusal::{SyncRefusal, internal, text};

/// `GET /sync/download-user-file`: the budget file as a zip, for anyone who may open it. The
/// blob as uploaded while it holds everything the server's live copy does; otherwise the live
/// copy packed, with other clients' messages and the server's own changes inside. Whether a
/// client accepts a packed file is unverified.
pub async fn get(
    State(state): State<AppState>,
    actor: Actor,
    headers: HeaderMap,
) -> Result<Response, SyncRefusal> {
    let Sent::Once(file_id) = sent(&headers, FILE_ID) else {
        return Err(text("Single file ID is required"));
    };
    let missing = || text("User or file not found");
    let file = existing(&state, Some(file_id), missing()).await?;
    ensure_reader(&state, &actor, &file).await?;
    let (mut lease, file) = reading(&state, &file, missing()).await?;
    let bytes = lease.download(&file, now_ms()).await;
    let Some(bytes) = bytes.map_err(|error| internal(&error))? else {
        // The row without a blob: upstream's `sendFile` answers 404.
        return Err(TextError::new(StatusCode::NOT_FOUND, "Not Found").into());
    };
    drop(lease);
    let disposition = format!("attachment;filename={}", file.id);
    let disposition = HeaderValue::from_str(&disposition).map_err(|error| internal(&error))?;
    let headers = [
        (CONTENT_DISPOSITION, disposition),
        (
            CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        ),
    ];
    Ok((headers, bytes).into_response())
}
