use fgbudget_file_store::FileId;
use fgbudget_utils::error_chain;
use tokio::sync::OwnedRwLockWriteGuard;

use crate::Registry;
use crate::slot::Slot;

/// The right to work on one file, held alone: no other lease, read or write, is held at the
/// same time. Every change to a file's blob, live copy or open budget goes through its lease,
/// so they happen one at a time.
pub struct Lease<'a> {
    pub(crate) registry: &'a Registry,
    pub(crate) id: FileId,
    pub(crate) slot: OwnedRwLockWriteGuard<Slot>,
}

impl<'a> Lease<'a> {
    pub(crate) fn new(
        registry: &'a Registry,
        id: FileId,
        slot: OwnedRwLockWriteGuard<Slot>,
    ) -> Self {
        Self { registry, id, slot }
    }

    pub fn file_id(&self) -> &FileId {
        &self.id
    }

    /// Says the group's log is about to grow outside `emit`: call it before appending, and
    /// `apply` after. A request that dies in between leaves the open copy marked behind, and
    /// the next use reopens it and catches it up from the log.
    pub async fn log_will_change(&mut self) {
        // Already behind: `apply` would take only this batch and miss the one before it.
        if self.slot.open.as_ref().is_some_and(|open| open.is_behind) {
            self.close().await;
        }
        if let Some(open) = self.slot.open.as_mut() {
            open.is_behind = true;
        }
    }

    /// Closes the budget if it is open. The next use opens it again and brings it up to the
    /// log, so closing is always safe.
    pub async fn close(&mut self) {
        let Some(open) = self.slot.open.take() else {
            return;
        };
        if let Err(error) = open.budget.close().await {
            let error = error_chain(&error);
            tracing::warn!(budget_id = %self.id, %error, "a budget did not close cleanly");
        }
    }
}

impl Drop for Lease<'_> {
    // A file with no open budget and nobody waiting needs no place in the map.
    fn drop(&mut self) {
        if self.slot.open.is_none() {
            let slot = OwnedRwLockWriteGuard::rwlock(&self.slot);
            self.registry.forget_unused(&self.id, slot);
        }
    }
}
