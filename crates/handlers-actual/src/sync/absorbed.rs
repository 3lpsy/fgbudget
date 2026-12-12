use std::collections::BTreeSet;

use chrono::Utc;
use fgbudget_handlers::AppState;
use fgbudget_merge::bury_revived;
use fgbudget_open_budgets::Lease;
use fgbudget_orm::file;
use fgbudget_sync_core::Message;
use fgbudget_utils::error_chain;

/// After a client's batch: a transaction a merge absorbed stays deleted, whatever a client
/// that had not seen the merge wrote to it. A failure is logged and the sync still answers;
/// the next batch that names the row tries again.
pub(super) async fn keep_absorbed_gone(
    state: &AppState,
    lease: &mut Lease<'_>,
    file: &file::Model,
    messages: &[Message],
) {
    let touched: BTreeSet<&str> = messages
        .iter()
        .filter(|message| message.dataset == "transactions")
        .map(|message| message.row.as_str())
        .collect();
    let Some(now) = state
        .scope
        .now_at(Utc::now())
        .filter(|_| !touched.is_empty())
    else {
        return;
    };
    let touched: Vec<String> = touched.into_iter().map(str::to_owned).collect();
    match bury_revived(&state.db, lease, file, now, &touched).await {
        Ok(0) => {}
        Ok(buried) => {
            tracing::info!(budget_id = %file.id, buried, "absorbed transactions kept gone")
        }
        Err(error) => {
            let error = error_chain(&error);
            tracing::error!(budget_id = %file.id, %error, "an absorbed transaction may be back");
        }
    }
}
