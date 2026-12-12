use axum::Json;
use axum::extract::State;
use fgbudget_extractors::ActualError;
use fgbudget_handlers::AppState;
use fgbudget_queries::find_owner;

use crate::error::query_error;

/// `GET /admin/owner-created/`. Public: a bare JSON boolean, whether the first sign-in has
/// happened. Unverified against a client.
pub async fn get(State(state): State<AppState>) -> Result<Json<bool>, ActualError> {
    let owner = find_owner(&state.db).await.map_err(query_error)?;
    Ok(Json(owner.is_some()))
}
