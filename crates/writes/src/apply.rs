use fgbudget_open_budgets::{Lease, RegistryError};
use fgbudget_orm::file;
use fgbudget_sync_core::Change;

/// Applies changes built by `fgbudget-changes` to a file's budget and returns how many
/// messages that made. An empty list writes nothing.
pub async fn apply_changes(
    lease: &mut Lease<'_>,
    file: &file::Model,
    changes: &[Change],
    now: u64,
) -> Result<usize, RegistryError> {
    if changes.is_empty() {
        return Ok(0);
    }
    Ok(lease.emit(file, changes, now).await?.len())
}
