use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use fgbudget_actual_file::Metadata;
use fgbudget_orm::file;
use fgbudget_sync_core::Budget;
use tokio::sync::RwLock;

use crate::Memo;

/// A live copy that is open, with what the registry tracks beside the database.
pub(crate) struct OpenBudget {
    pub budget: Budget,
    /// The sync group whose log the copy was brought up to.
    pub group_id: String,
    /// `live/metadata.json`, kept in step with the `prefs` messages applied.
    pub metadata: Metadata,
    /// Whether the stored blob still holds everything this copy does.
    pub is_blob_current: bool,
    /// What requests worked out from the copy since its last change.
    pub memo: Arc<Memo>,
    /// The group's log is growing outside `emit` and this copy has not taken the new
    /// messages yet. Still set at the next use, it means the request died in between.
    pub is_behind: bool,
    pub _counted: Counted,
}

/// One open budget in the registry's count for as long as it lives, so a budget dropped
/// with a cancelled request is uncounted like one that was closed.
pub(crate) struct Counted(Arc<AtomicUsize>);

impl Counted {
    pub(crate) fn new(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::Relaxed);
        Self(Arc::clone(count))
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// One file's place in the registry. Whoever holds its write lock is the file's only writer;
/// readers share the read lock while no writer holds or waits for it.
#[derive(Default)]
pub(crate) struct Slot {
    pub open: Option<OpenBudget>,
}

impl Slot {
    /// The open budget when it follows the log `file` names and is not marked behind: one a
    /// reader can use as it is, with nothing to open or catch up.
    pub(crate) fn current(&self, file: &file::Model) -> Option<&OpenBudget> {
        let open = self.open.as_ref()?;
        let group_id = file.group_id.as_deref();
        let is_current = !open.is_behind && group_id == Some(open.group_id.as_str());
        is_current.then_some(open)
    }
}

pub(crate) struct Entry {
    pub slot: Arc<RwLock<Slot>>,
    /// The registry's tick at the last lock, for choosing what to close first.
    pub last_used: u64,
    /// When it was last locked, for closing what nobody has used in a while.
    pub used_at: Instant,
}
