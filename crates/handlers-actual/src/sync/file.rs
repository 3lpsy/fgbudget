use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_file_store::FileId;
use fgbudget_guards::{GuardError, ensure_file_administrator, ensure_file_reader};
use fgbudget_handlers::AppState;
use fgbudget_open_budgets::{Lease, ReadLease};
use fgbudget_orm::file;
use fgbudget_queries::{find_file, is_id};

use super::refusal::{SyncRefusal, denied, internal, query, text};

/// Upstream's `verifyFileExists`: an id that is not one is `invalid fileId`; a file that is
/// missing or tombstoned gets the refusal the route words for it.
pub(crate) async fn existing(
    state: &AppState,
    file_id: Option<&str>,
    missing: SyncRefusal,
) -> Result<file::Model, SyncRefusal> {
    let file_id = file_id.filter(|id| is_id(id));
    let file_id = file_id.ok_or_else(|| text("invalid fileId"))?;
    match find_file(&state.db, file_id).await.map_err(query)? {
        Some(file) if !file.deleted => Ok(file),
        _ => Err(missing),
    }
}

/// Upstream's access check: the owner, an admin, or a user the file was given to.
pub(crate) async fn ensure_reader(
    state: &AppState,
    actor: &Actor,
    file: &file::Model,
) -> Result<(), SyncRefusal> {
    match ensure_file_reader(&state.db, actor, file).await {
        Ok(()) => Ok(()),
        Err(GuardError::Denied(_)) => Err(denied()),
        Err(GuardError::Query(error)) => Err(query(error)),
    }
}

/// Upstream's owner check: the owner or an admin.
pub(crate) fn ensure_owner(actor: &Actor, file: &file::Model) -> Result<(), SyncRefusal> {
    ensure_file_administrator(actor, file).map_err(|_| denied())
}

/// The file's lease, and its row read again under it: another request may have reset,
/// uploaded or deleted the file while this one waited.
pub(crate) async fn locked<'a>(
    state: &'a AppState,
    file: &file::Model,
    missing: SyncRefusal,
) -> Result<(Lease<'a>, file::Model), SyncRefusal> {
    let id = FileId::parse(&file.id).map_err(|error| internal(&error))?;
    let lease = state.budgets.lock(&id).await;
    let file = existing(state, Some(&file.id), missing).await?;
    Ok((lease, file))
}

/// `locked` for a route that only reads: the lease is shared with the file's other readers.
pub(crate) async fn reading<'a>(
    state: &'a AppState,
    file: &file::Model,
    missing: SyncRefusal,
) -> Result<(ReadLease<'a>, file::Model), SyncRefusal> {
    let id = FileId::parse(&file.id).map_err(|error| internal(&error))?;
    let lease = state.budgets.read(&id).await;
    let file = existing(state, Some(&file.id), missing).await?;
    Ok((lease, file))
}

/// Wall time in milliseconds, as the clocks of a budget count it.
pub(crate) fn now_ms() -> u64 {
    u64::try_from(Utc::now().timestamp_millis()).unwrap_or_default()
}
