use std::sync::Arc;

use fgbudget_actual_file::{DB_FILE, Metadata, OpenMode, open};
use fgbudget_notices::{Notice, Source, codes, messages};
use fgbudget_orm::file;
use fgbudget_queries::{find_file, set_blob_current, set_live_copy_log_gap, sync_log_root};
use fgbudget_sync_core::{Applied, Budget};
use fgbudget_trace_context::{Operation, Unit};
use fgbudget_utils::error_chain;

use crate::log::load_log;
use crate::slot::OpenBudget;
use crate::{Lease, Memo, RegistryError};

impl Lease<'_> {
    /// The file's budget, open and holding every message of its group's log. For reading:
    /// changes go through `apply` and `emit`. `now` is wall time in milliseconds.
    pub async fn budget(&mut self, file: &file::Model, now: u64) -> Result<&Budget, RegistryError> {
        self.ensure_open(file, now).await?;
        let open = self.slot.open.as_ref().ok_or(RegistryError::NotOpen)?;
        Ok(&open.budget)
    }

    /// What was worked out from the open copy since it last changed, for a reader to look
    /// in before it asks the copy again. Opens the budget as `budget` does.
    pub async fn memo(&mut self, file: &file::Model, now: u64) -> Result<Arc<Memo>, RegistryError> {
        self.ensure_open(file, now).await?;
        let open = self.slot.open.as_ref().ok_or(RegistryError::NotOpen)?;
        Ok(open.memo.clone())
    }

    /// Opens the live copy unless it is open. A copy that is missing is built from the blob
    /// and the log; one that cannot be opened or caught up is derived data and is built anew.
    pub(crate) async fn ensure_open(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<(), RegistryError> {
        // The log grew and the request that grew it died before this copy took the
        // messages. Opening applies the whole log.
        if self.slot.open.as_ref().is_some_and(|open| open.is_behind) {
            self.close().await;
        }
        self.ensure_on_log(file, now).await
    }

    /// `ensure_open` for the caller that is about to apply what the copy is behind by.
    pub(crate) async fn ensure_on_log(
        &mut self,
        file: &file::Model,
        now: u64,
    ) -> Result<(), RegistryError> {
        let group_id = file.group_id.as_deref();
        let group_id = group_id.ok_or(RegistryError::NeedsUpload)?;
        if self.is_open_on(group_id) {
            return Ok(());
        }
        // A caller may have read its row before it got the lease. A reset or an upload since
        // then changed the group, and the row as it is now names the log this copy follows.
        let current = self.current_group().await?;
        if self.is_open_on(&current) {
            return Ok(());
        }
        let group_id = current.as_str();
        self.close().await;
        if !self.registry.store.has_live(&self.id, DB_FILE).await? {
            self.rebuild_from_blob(group_id, now).await?;
        }
        let open = match self.open_live(group_id, now).await {
            Ok(open) => open,
            Err(error) => {
                let error = error_chain(&error);
                tracing::warn!(budget_id = %self.id, %error, "rebuilding an unusable live copy");
                self.rebuild_from_blob(group_id, now).await?;
                // News, not a fault: nothing is asked of anyone.
                let notice = Notice::info(
                    Source::Sync,
                    codes::LIVE_COPY_REBUILT,
                    messages::LIVE_COPY_REBUILT,
                );
                fgbudget_notices::report(&self.registry.db, notice.for_budget(&file.id)).await;
                self.open_live(group_id, now).await?
            }
        };
        self.slot.open = Some(open);
        self.registry.close_idle(&self.id).await;
        Ok(())
    }

    fn is_open_on(&self, group_id: &str) -> bool {
        let open = self.slot.open.as_ref();
        open.is_some_and(|open| open.group_id == group_id)
    }

    /// The file's sync group as its row says now, under the lease.
    async fn current_group(&self) -> Result<String, RegistryError> {
        let row = find_file(&self.registry.db, self.id.as_str()).await?;
        row.and_then(|row| row.group_id)
            .ok_or(RegistryError::NeedsUpload)
    }

    /// Opens the copy on disk and brings it up to the log. A copy whose trie root still
    /// differs from the log's by the recorded gap holds the log and is taken as it is. Any
    /// other has the whole log applied, which skips what it holds: that repairs a copy a
    /// crash left between the log's commit and its own.
    async fn open_live(&self, group_id: &str, now: u64) -> Result<OpenBudget, RegistryError> {
        let registry = self.registry;
        let dir = registry.store.live_dir(&self.id);
        let (node, copy) = self.live_copy().await?;
        let db = open(&dir.join(DB_FILE), OpenMode::ReadWrite).await?;
        let budget = Budget::open(db, node).await?;
        let caught_up = async {
            let metadata = Metadata::read(&dir).await?;
            if copy.log_gap == Some(self.log_gap(&budget, group_id).await?) {
                return Ok((metadata, Applied::default()));
            }
            let unit = Unit::new(Operation::SyncReplay).with_budget(self.id.as_str());
            let replayed = async {
                let log = load_log(&registry.db, group_id).await?;
                Ok::<_, RegistryError>(budget.apply(&log, now).await?)
            };
            let applied = unit.run_result(replayed).await?;
            tracing::info!(
                budget_id = %self.id,
                recorded = applied.recorded,
                "a reopened live copy was brought up to its sync log"
            );
            let log_gap = self.log_gap(&budget, group_id).await?;
            set_live_copy_log_gap(&registry.db, self.id.as_str(), log_gap).await?;
            Ok::<_, RegistryError>((metadata, applied))
        };
        let (metadata, applied) = match caught_up.await {
            Ok(caught_up) => caught_up,
            Err(error) => {
                // Closed before the caller replaces the directory under it.
                let _ = budget.close().await;
                return Err(error);
            }
        };
        let mut open = OpenBudget {
            budget,
            group_id: group_id.to_owned(),
            metadata,
            is_blob_current: copy.is_blob_current,
            memo: Arc::default(),
            is_behind: false,
            _counted: registry.counted(),
        };
        self.record(&mut open, &applied).await?;
        Ok(open)
    }

    /// The copy's trie root XOR the log's. Both are XORs over their messages, so it stays the
    /// same while every message reaches both, and changes when one reached only the log.
    pub(crate) async fn log_gap(
        &self,
        budget: &Budget,
        group_id: &str,
    ) -> Result<i32, RegistryError> {
        let copy_root = budget.clock().await?.merkle.root_hash();
        Ok(copy_root ^ sync_log_root(&self.registry.db, group_id).await?)
    }

    /// What a batch means beyond the tables: `prefs` messages go into `metadata.json`, and a
    /// message the copy did not hold makes the stored blob stale.
    pub(crate) async fn record(
        &self,
        open: &mut OpenBudget,
        applied: &Applied,
    ) -> Result<(), RegistryError> {
        let registry = self.registry;
        if !applied.prefs.is_empty() {
            for pref in &applied.prefs {
                pref.mirror(&mut open.metadata);
            }
            let dir = registry.store.live_dir(&self.id);
            open.metadata.write(&dir).await?;
        }
        if applied.recorded > 0 && open.is_blob_current {
            set_blob_current(&registry.db, self.id.as_str(), false).await?;
            open.is_blob_current = false;
        }
        Ok(())
    }
}
