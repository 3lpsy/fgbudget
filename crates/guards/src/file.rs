use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_queries::{QueryError, has_file_access};
use sea_orm::ConnectionTrait;

use crate::Denied;

#[derive(Debug, thiserror::Error)]
pub enum GuardError {
    #[error(transparent)]
    Denied(#[from] Denied),
    #[error(transparent)]
    Query(#[from] QueryError),
}

/// Whether the actor may administer a file: share it, hand it over, delete or reset it.
/// Upstream's owner check: the file's owner, or any admin.
pub fn is_file_administrator(actor: &Actor, file: &file::Model) -> bool {
    actor.is_admin() || file.owner_id == actor.user_id
}

pub fn ensure_file_administrator(actor: &Actor, file: &file::Model) -> Result<(), Denied> {
    if is_file_administrator(actor, file) {
        Ok(())
    } else {
        Err(Denied)
    }
}

/// Whether the actor may open a file: download it, sync it, rename it. Upstream's access
/// check: an administrator of it, or a user it was given to.
pub async fn is_file_reader<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    file: &file::Model,
) -> Result<bool, QueryError> {
    if is_file_administrator(actor, file) {
        return Ok(true);
    }
    has_file_access(db, &file.id, &actor.user_id).await
}

pub async fn ensure_file_reader<C: ConnectionTrait>(
    db: &C,
    actor: &Actor,
    file: &file::Model,
) -> Result<(), GuardError> {
    if is_file_reader(db, actor, file).await? {
        Ok(())
    } else {
        Err(Denied.into())
    }
}
