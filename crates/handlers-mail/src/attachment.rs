use axum::http::HeaderValue;
use axum::http::header::{
    CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::response::{IntoResponse, Response};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::attachment_bytes;
use fgbudget_wire_meta::ApiError;

use super::data::{ensure_enabled, mail_error};
use super::detail::message;

// The types a kept file may be served as; anything else, SVG too, goes out as bytes.
const SERVED_TYPES: [&str; 6] = [
    "application/pdf",
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/heic",
];
const MAX_NAME_CHARS: usize = 100;

// A sender's file name reduced to what a header carries safely.
fn file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .take(MAX_NAME_CHARS)
        .collect();
    let safe = safe.trim_start_matches('.');
    if safe.is_empty() {
        "attachment".to_owned()
    } else {
        safe.to_owned()
    }
}

/// A kept file of a message, as a download only: never shown in the page that asks for it.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
    index: u32,
) -> Result<Response, ApiError> {
    let (file, bytes) = content(state, scope, id, index).await?;
    let wanted = file.content_type.to_ascii_lowercase();
    let content_type = SERVED_TYPES
        .into_iter()
        .find(|served| *served == wanted)
        .unwrap_or("application/octet-stream");
    let disposition = format!("attachment; filename=\"{}\"", file_name(&file.name));
    let disposition = HeaderValue::from_str(&disposition)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));
    let headers = [
        (CONTENT_TYPE, HeaderValue::from_static(content_type)),
        (CONTENT_DISPOSITION, disposition),
        (X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        (
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("sandbox; default-src 'none'"),
        ),
    ];
    Ok((headers, bytes).into_response())
}

pub async fn content(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
    index: u32,
) -> Result<(fgbudget_mail::Attachment, Vec<u8>), ApiError> {
    ensure_enabled(state)?;
    let found = message(state, scope, id).await?;
    let kept = attachment_bytes(&state.db, &found.id, index)
        .await
        .map_err(mail_error)?;
    let (file, bytes) = kept.ok_or_else(|| ApiError::not_found("No kept file at that place"))?;
    Ok((file, bytes))
}
