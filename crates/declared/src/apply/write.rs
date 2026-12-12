use fgbudget_open_budgets::Lease;
use fgbudget_orm::file;
use fgbudget_sync_core::Change;

use crate::DeclaredError;

/// The one way a declared budget is written: the changes become messages of the server's
/// clock in the group log and its trie, then in the live copy, where every client finds them
/// at its next sync. Every write of this crate comes through here.
pub(super) async fn apply_changes(
    lease: &mut Lease<'_>,
    file: &file::Model,
    changes: &[Change],
    now: u64,
) -> Result<(), DeclaredError> {
    if changes.is_empty() {
        return Ok(());
    }
    lease.emit(file, changes, now).await?;
    Ok(())
}
