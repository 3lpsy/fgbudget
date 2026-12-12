use std::sync::Arc;

use fgbudget_file_store::FileId;
use fgbudget_orm::file;
use fgbudget_queries::find_file;
use fgbudget_sync_core::Budget;
use fgbudget_utils::error_chain;
use tokio::sync::OwnedRwLockReadGuard;

use crate::download::{Scratch, packed};
use crate::slot::{OpenBudget, Slot};
use crate::{Lease, Memo, Registry, RegistryError};

/// The right to read one file beside its other readers. While it is shared no writer holds the
/// file, so its row, its open budget and the memo stay as they were when it was taken. A budget
/// that is not open and current needs a writer's work first: the lease then takes the file
/// alone and keeps it so until dropped.
pub struct ReadLease<'a> {
    registry: &'a Registry,
    id: FileId,
    held: Held<'a>,
}

enum Held<'a> {
    Shared(OwnedRwLockReadGuard<Slot>),
    Alone(Lease<'a>),
    /// Between the two, while the write lock is awaited, or after the file was found deleted.
    Waiting,
}

impl<'a> From<Lease<'a>> for ReadLease<'a> {
    fn from(lease: Lease<'a>) -> Self {
        Self {
            registry: lease.registry,
            id: lease.id.clone(),
            held: Held::Alone(lease),
        }
    }
}

impl<'a> ReadLease<'a> {
    pub(crate) fn new(
        registry: &'a Registry,
        id: FileId,
        slot: OwnedRwLockReadGuard<Slot>,
    ) -> Self {
        Self {
            registry,
            id,
            held: Held::Shared(slot),
        }
    }

    pub fn file_id(&self) -> &FileId {
        &self.id
    }

    /// Whether other readers may hold the file beside this lease now.
    pub fn is_shared(&self) -> bool {
        matches!(self.held, Held::Shared(_))
    }

    /// Whether an empty sync can serve the log without opening or repairing the live copy.
    pub fn is_current_shared(&self, file: &file::Model) -> bool {
        matches!(&self.held, Held::Shared(slot) if slot.current(file).is_some())
    }

    /// The lease itself while it is held alone, for a holder that took it with `lock` to write.
    pub fn alone(&mut self) -> Option<&mut Lease<'a>> {
        match &mut self.held {
            Held::Alone(lease) => Some(lease),
            _ => None,
        }
    }

    /// The file's budget, open and holding every message of its group's log, as
    /// `Lease::budget` gives it. For reading only: nothing here changes it.
    pub async fn budget(&mut self, file: &file::Model, now: u64) -> Result<&Budget, RegistryError> {
        Ok(&self.current(file, now).await?.budget)
    }

    /// The open copy's `Memo`, as `Lease::memo` gives it. Readers beside each other may
    /// work out the same answer twice; each puts the same value.
    pub async fn memo(&mut self, file: &file::Model, now: u64) -> Result<Arc<Memo>, RegistryError> {
        Ok(self.current(file, now).await?.memo.clone())
    }

    /// The bytes a client downloads, as `Lease::download` gives them. A shared lease packs
    /// beside other readers; when that fails the file is taken alone and packed again there,
    /// which closes a copy that cannot be packed and serves the blob.
    pub async fn download(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<Option<Vec<u8>>, RegistryError> {
        if let Held::Shared(slot) = &self.held
            && let Some(open) = slot.current(file)
        {
            let part = Scratch::Part(self.registry.next_part());
            match packed(self.registry, &self.id, open, file, part).await {
                Ok(Some(packed)) => return Ok(Some(packed)),
                Ok(None) => return Ok(self.registry.store.read_blob(&self.id).await?),
                Err(error) => {
                    let error = error_chain(&error);
                    tracing::warn!(budget_id = %self.id, %error, "packing again, alone");
                }
            }
        }
        self.alone_now().await?.download(file, now).await
    }

    /// The open budget: as it is while shared and current, else opened under the file alone.
    async fn current(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<&OpenBudget, RegistryError> {
        if !self.is_current_shared(file) {
            self.alone_now().await?.ensure_open(file, now).await?;
        }
        let slot = match &self.held {
            Held::Shared(slot) => &**slot,
            Held::Alone(lease) => &*lease.slot,
            Held::Waiting => return Err(RegistryError::NotOpen),
        };
        slot.open.as_ref().ok_or(RegistryError::NotOpen)
    }

    /// Takes the file alone in place of the shared read, and reads its row again: a writer
    /// may have deleted it in between, and a deleted file is not opened for a reader.
    async fn alone_now(&mut self) -> Result<&mut Lease<'a>, RegistryError> {
        if !matches!(self.held, Held::Alone(_)) {
            // Let go first: waiting for the write lock while holding a read waits forever.
            self.held = Held::Waiting;
            let lease = self.registry.lock(&self.id).await;
            let row = find_file(&self.registry.db, self.id.as_str()).await?;
            if row.is_none_or(|row| row.deleted) {
                return Err(RegistryError::Deleted);
            }
            self.held = Held::Alone(lease);
        }
        self.alone().ok_or(RegistryError::NotOpen)
    }
}

impl Drop for ReadLease<'_> {
    // As a lease's: a file with no open budget and nobody else on it leaves the map.
    fn drop(&mut self) {
        if let Held::Shared(slot) = &self.held
            && slot.open.is_none()
        {
            let lock = OwnedRwLockReadGuard::rwlock(slot);
            self.registry.forget_unused(&self.id, lock);
        }
    }
}
