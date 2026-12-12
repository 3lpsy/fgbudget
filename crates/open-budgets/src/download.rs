use fgbudget_file_store::{Area, FileId};
use fgbudget_orm::file;
use fgbudget_sync_core::pack;
use fgbudget_trace_context::{Operation, Unit};
use fgbudget_utils::error_chain;

use crate::log::load_log;
use crate::slot::OpenBudget;
use crate::{Lease, Registry, RegistryError};

/// Where a pack works: the whole scratch area while the file is held alone, which also clears
/// what an interrupted pack left, else a part of its own beside other readers' packs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Scratch {
    Whole,
    Part(u64),
}

impl Lease<'_> {
    /// The bytes a client downloads, or `None` when nothing is stored for the file. While the
    /// stored blob holds everything the live copy does it is served as uploaded; otherwise the
    /// live copy is packed, self-consistent, with the group's whole log inside. A copy that
    /// cannot be packed falls back to the blob, which is what upstream always serves.
    pub async fn download(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<Option<Vec<u8>>, RegistryError> {
        if file.group_id.is_some() {
            match self.packed(file, now).await {
                Ok(Some(packed)) => return Ok(Some(packed)),
                Ok(None) => {}
                Err(error) => {
                    let error = error_chain(&error);
                    tracing::error!(budget_id = %self.id, %error, "serving the blob: no pack");
                    self.close().await;
                }
            }
        }
        Ok(self.registry.store.read_blob(&self.id).await?)
    }

    /// The same bytes for a backup: a live copy that cannot be packed is an error here, since
    /// the blob in its place would silently lack every change since it was uploaded.
    pub async fn download_whole(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<Option<Vec<u8>>, RegistryError> {
        if file.group_id.is_some() {
            match self.packed(file, now).await {
                Ok(Some(packed)) => return Ok(Some(packed)),
                Ok(None) => {}
                Err(error) => {
                    self.close().await;
                    return Err(error);
                }
            }
        }
        Ok(self.registry.store.read_blob(&self.id).await?)
    }

    /// The live copy packed, or `None` when the stored blob is just as current.
    async fn packed(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<Option<Vec<u8>>, RegistryError> {
        self.ensure_open(file, now).await?;
        let open = self.slot.open.as_ref().ok_or(RegistryError::NotOpen)?;
        packed(self.registry, &self.id, open, file, Scratch::Whole).await
    }
}

/// The open copy packed in `scratch`, or `None` when the stored blob is just as current.
pub(crate) async fn packed(
    registry: &Registry,
    id: &FileId,
    open: &OpenBudget,
    file: &file::Model,
    scratch: Scratch,
) -> Result<Option<Vec<u8>>, RegistryError> {
    if open.is_blob_current {
        return Ok(None);
    }
    let log = load_log(&registry.db, &open.group_id).await?;
    let store = &registry.store;
    let dir = match scratch {
        Scratch::Whole => store.fresh(id, Area::Scratch).await?,
        Scratch::Part(part) => store.fresh_part(id, Area::Scratch, part).await?,
    };
    let unit = Unit::new(Operation::SyncPack).with_budget(&file.id);
    let packed = unit
        .run_result(pack(&open.budget, &open.metadata, log, &dir))
        .await;
    match scratch {
        Scratch::Whole => store.discard(id, Area::Scratch).await?,
        Scratch::Part(part) => store.discard_part(id, Area::Scratch, part).await?,
    }
    Ok(Some(packed?))
}
