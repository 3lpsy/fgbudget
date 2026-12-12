use fgbudget_actual_file::{
    BudgetFileError, DB_FILE, Limits, OpenMode, Unpacked, ensure_views, open, unpack,
};
use fgbudget_actual_migrations::{MigrationSet, migrate};
use fgbudget_file_store::Area;
use fgbudget_hlc::NodeId;
use fgbudget_orm::live_copy;
use fgbudget_queries::{ensure_live_copy, set_blob_current, set_live_copy_log_gap};
use fgbudget_sync_core::{Rebuilt, generate_node_id, rebuild};
use fgbudget_trace_context::{Operation, Unit};

use crate::log::load_log;
use crate::{Lease, RegistryError};

/// An upload that passed validation and sits unpacked in the file's staging directory.
#[derive(Debug)]
pub struct Staged {
    unpacked: Unpacked,
}

impl Lease<'_> {
    /// Validates an uploaded zip by unpacking it into the staging directory. A refusal leaves
    /// nothing behind and changes nothing stored; `RegistryError::as_unpack` names the rule.
    pub async fn stage(&mut self, zip: &[u8]) -> Result<Staged, RegistryError> {
        let store = &self.registry.store;
        let dir = store.fresh(&self.id, Area::Staging).await?;
        match unpack(zip, &Limits::default(), &dir).await {
            Ok(unpacked) => Ok(Staged { unpacked }),
            Err(error) => {
                store.discard(&self.id, Area::Staging).await?;
                Err(error.into())
            }
        }
    }

    /// Closes the budget and removes the live copy from disk: what a reset leaves, and the
    /// first step of replacing a blob.
    pub async fn discard_live(&mut self) -> Result<(), RegistryError> {
        self.close().await;
        Ok(self.registry.store.remove_live(&self.id).await?)
    }

    /// Stores the uploaded bytes as the file's blob. The live copy is removed first, so a
    /// crash from here on leaves a file whose copy is rebuilt from the blob now stored.
    pub async fn store_blob(&mut self, zip: &[u8]) -> Result<(), RegistryError> {
        self.discard_live().await?;
        Ok(self.registry.store.write_blob(&self.id, zip).await?)
    }

    /// Makes the staged upload the live copy: migrated if it is behind, with every message of
    /// the group's log it lacks applied, under the server's node. `now` is wall time in
    /// milliseconds. The file's row must exist.
    pub async fn install(
        &mut self,
        staged: Staged,
        group_id: &str,
        now: u64,
    ) -> Result<Rebuilt, RegistryError> {
        let registry = self.registry;
        let dir = registry.store.area_dir(&self.id, Area::Staging);
        let node = self.node().await?;
        if let MigrationSet::Behind(_) = staged.unpacked.migrations {
            let metadata = serde_json::to_value(&staged.unpacked.metadata)
                .map_err(|_| BudgetFileError::InvalidMetadata)?;
            let db = open(&dir.join(DB_FILE), OpenMode::ReadWrite).await?;
            let migrated = migrate(&db, Some(&metadata)).await;
            let viewed = ensure_views(&db).await;
            db.close().await?;
            migrated.map_err(BudgetFileError::from)?;
            viewed?;
        }
        let log = load_log(&registry.db, group_id).await?;
        let (budget, rebuilt) = rebuild(&dir, &log, node, now).await?;
        // Under the lease nothing is appended meanwhile: the copy holds the log as it is.
        let log_gap = self.log_gap(&budget, group_id).await;
        // The directory is renamed next, and SQLite names its journal by path: close first.
        budget.close().await?;
        let log_gap = log_gap?;
        self.close().await;
        registry.store.promote_staging(&self.id).await?;
        let is_blob_current = rebuilt.applied.recorded == 0;
        set_blob_current(&registry.db, self.id.as_str(), is_blob_current).await?;
        set_live_copy_log_gap(&registry.db, self.id.as_str(), log_gap).await?;
        Ok(rebuilt)
    }

    /// The live copy anew, from the stored blob and the group's log.
    pub(crate) async fn rebuild_from_blob(
        &mut self,
        group_id: &str,
        now: u64,
    ) -> Result<(), RegistryError> {
        let unit = Unit::new(Operation::SyncRebuild).with_budget(&self.id.to_string());
        unit.run_result(async {
            let blob = self.registry.store.read_blob(&self.id).await?;
            let staged = self.stage(&blob.ok_or(RegistryError::NoBlob)?).await?;
            self.install(staged, group_id, now).await?;
            Ok(())
        })
        .await
    }

    /// The server's node in this budget, made the first time it is asked for.
    pub(crate) async fn node(&self) -> Result<NodeId, RegistryError> {
        Ok(self.live_copy().await?.0)
    }

    /// The node and what the server database records of the copy.
    pub(crate) async fn live_copy(&self) -> Result<(NodeId, live_copy::Model), RegistryError> {
        let fresh = generate_node_id().to_string();
        let copy = ensure_live_copy(&self.registry.db, self.id.as_str(), &fresh).await?;
        let node = copy.node_id.parse().map_err(|_| RegistryError::NodeId)?;
        Ok((node, copy))
    }
}
