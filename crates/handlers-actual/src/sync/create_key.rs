use axum::extract::State;
use fgbudget_actual_wire::FileRequest;
use fgbudget_extractors::{Actor, ActualJson};
use fgbudget_handlers::AppState;

use super::file::{ensure_owner, existing};
use super::refusal::{SyncRefusal, no_encryption, text};

/// `POST /sync/user-create-key`: always refused. The server reads and writes budgets, which
/// it could not do through a key only clients hold. Upstream's own refusals come first, so
/// nobody learns more about a file than upstream tells them.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    ActualJson(request): ActualJson<FileRequest>,
) -> Result<(), SyncRefusal> {
    let file = existing(&state, request.file_id(), text("file-not-found")).await?;
    ensure_owner(&actor, &file)?;
    Err(no_encryption())
}
