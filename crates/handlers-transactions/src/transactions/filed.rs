use chrono::Utc;
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::inbox_error;

/// Closes the open `categorize` items of transactions a request just filed or deleted, so
/// the inbox agrees with the budget before the answer leaves. Nothing while the inbox is off.
pub(crate) async fn close_filed(
    state: &AppState,
    file_id: &str,
    transaction_ids: &[String],
) -> Result<(), ApiError> {
    let Some(worker) = &state.bridge else {
        return Ok(());
    };
    if transaction_ids.is_empty() {
        return Ok(());
    }
    let closed = worker
        .inbox()
        .close_filed(file_id, transaction_ids, Utc::now());
    closed.await.map(|_| ()).map_err(inbox_error)
}
