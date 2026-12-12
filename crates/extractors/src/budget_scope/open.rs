use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use fgbudget_changes::Now;
use fgbudget_open_budgets::{Lease, ReadLease};
use fgbudget_orm::file;
use fgbudget_sync_core::Change;
use fgbudget_wire_meta::ApiError;

use super::ScopeSettings;
use super::read::{ReadBudget, refused};

/// One budget, held alone for the rest of a request: read it as a `ReadBudget`, change it
/// through `emit`. Dropping it lets the next request at the file in.
pub struct OpenBudget<'a>(ReadBudget<'a>);

impl<'a> OpenBudget<'a> {
    pub(super) fn new(
        lease: Lease<'a>,
        file: file::Model,
        now: Now,
        settings: Arc<ScopeSettings>,
    ) -> Self {
        Self(ReadBudget::new(ReadLease::from(lease), file, now, settings))
    }

    /// Makes a change the way every server-made change is made: as messages in the group
    /// log, its trie and the live copy. No changes is no write, as the builders mean it.
    pub async fn emit(&mut self, changes: &[Change]) -> Result<(), ApiError> {
        if changes.is_empty() {
            return Ok(());
        }
        let now = self.0.now().millis;
        let (lease, file) = self.lease()?;
        let emitted = lease.emit(file, changes, now).await;
        emitted.map(|_| ()).map_err(refused)
    }

    pub async fn emit_ignore(
        &mut self,
        changes: &[Change],
        record: fgbudget_queries::IgnoreRecord,
    ) -> Result<(), ApiError> {
        let now = self.0.now().millis;
        let (lease, file) = self.lease()?;
        lease
            .emit_recorded(file, changes, now, Some(record))
            .await
            .map(|_| ())
            .map_err(refused)
    }

    pub async fn emit_recurring(
        &mut self,
        changes: &[Change],
        record: fgbudget_queries::RecurringRecord,
    ) -> Result<(), ApiError> {
        let now = self.0.now().millis;
        let (lease, file) = self.lease()?;
        lease
            .emit_recurring(file, changes, now, record)
            .await
            .map_err(refused)
    }

    /// The lease and the file, for a service that makes its own changes under them.
    pub fn lease(&mut self) -> Result<(&mut Lease<'a>, &file::Model), ApiError> {
        let (lease, file) = self.0.parts();
        let Some(lease) = lease.alone() else {
            // Built only from a lease taken alone, which never becomes shared.
            tracing::error!("a budget opened to write is not held alone");
            return Err(ApiError::panic("Internal server error"));
        };
        Ok((lease, file))
    }
}

impl<'a> Deref for OpenBudget<'a> {
    type Target = ReadBudget<'a>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for OpenBudget<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
