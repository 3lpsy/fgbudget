use axum::http::StatusCode;
use fgbudget_auth::Actor;
use fgbudget_extractors::ActualError;
use fgbudget_guards::is_file_administrator;
use fgbudget_handlers::AppState;
use fgbudget_orm::file;
use fgbudget_queries::find_file;

use crate::error::{query_error, refused};

/// Upstream's refusal on every access route but the list, which answers 403 instead.
pub(crate) fn file_denied() -> ActualError {
    refused("file-denied", "You don't have permissions over this file")
}

/// The file a sharing request names, for its owner or an admin. Upstream's order: anyone
/// else is refused with `denied` whether or not the file exists, so only an admin can learn
/// that an id names no file.
pub(crate) async fn administered_file(
    state: &AppState,
    actor: &Actor,
    file_id: Option<&str>,
    denied: ActualError,
) -> Result<file::Model, ActualError> {
    let found = find_file(&state.db, file_id.unwrap_or_default())
        .await
        .map_err(query_error)?;
    match found {
        Some(file) if is_file_administrator(actor, &file) => Ok(file),
        None if actor.is_admin() => Err(ActualError::new(StatusCode::NOT_FOUND, "invalid-file-id")
            .with_details("File not found at server")),
        _ => Err(denied),
    }
}
