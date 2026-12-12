use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use fgbudget_file_store::{FileId, FileStore};
use fgbudget_orm::DbConnection;
use tokio::sync::RwLock;

use crate::slot::{Counted, Entry, Slot};
use crate::{Lease, ReadLease};

/// The files with a lease or an open budget, and a counter that orders their use.
#[derive(Default)]
pub(crate) struct Entries {
    pub map: HashMap<FileId, Entry>,
    tick: u64,
}

/// The budgets the server has open. A file is changed only through its `Lease`, so a budget
/// never has two writers, and read beside other readers through a `ReadLease`; at most
/// `capacity` budgets stay open between requests.
pub struct Registry {
    data_dir: PathBuf,
    pub(crate) store: FileStore,
    pub(crate) db: DbConnection,
    capacity: usize,
    idle_after: Option<Duration>,
    entries: Mutex<Entries>,
    open: Arc<AtomicUsize>,
    /// Numbers the scratch parts of shared packs, so two never share a directory.
    parts: AtomicU64,
}

impl Registry {
    /// How many budgets stay open when nobody uses them. A household has a handful.
    pub const DEFAULT_CAPACITY: usize = 16;

    /// `data_dir` holds `budgets/`; `db` is the server database with the group logs.
    pub fn new(data_dir: &Path, db: DbConnection) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            store: FileStore::new(data_dir),
            db,
            capacity: Self::DEFAULT_CAPACITY,
            idle_after: None,
            entries: Mutex::default(),
            open: Arc::default(),
            parts: AtomicU64::default(),
        }
    }

    pub fn with_capacity(mut self, capacity: usize) -> Self {
        self.capacity = capacity;
        self
    }

    /// How long a budget nobody uses stays open before `close_unused` closes it. None, the
    /// default, keeps it open until the capacity pushes it out.
    pub fn with_idle_close(mut self, idle_after: Option<Duration>) -> Self {
        self.idle_after = idle_after;
        self
    }

    /// Where `budgets/` lives: the directory a `FreshBudget` is built in.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// How many budgets are open now.
    pub fn open_count(&self) -> usize {
        self.open.load(Ordering::Relaxed)
    }

    /// The most budgets kept open between requests.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    // The map is only ever read or changed whole, so a panic elsewhere cannot leave it torn.
    fn entries(&self) -> MutexGuard<'_, Entries> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts one budget as open until the returned value is dropped.
    pub(crate) fn counted(&self) -> Counted {
        Counted::new(&self.open)
    }

    /// Waits for the file and returns its lease: the right to work on it, alone, until dropped.
    pub async fn lock(&self, id: &FileId) -> Lease<'_> {
        Lease::new(self, id.clone(), self.slot(id).write_owned().await)
    }

    /// Waits for the file's writer, when one holds it or asked first, and returns a lease
    /// shared with its other readers. Waiters of both kinds get the file in the order they asked.
    pub async fn read(&self, id: &FileId) -> ReadLease<'_> {
        ReadLease::new(self, id.clone(), self.slot(id).read_owned().await)
    }

    /// The file's place, made on first use and marked as used now.
    fn slot(&self, id: &FileId) -> Arc<RwLock<Slot>> {
        let mut entries = self.entries();
        entries.tick += 1;
        let tick = entries.tick;
        let entry = entries.map.entry(id.clone()).or_insert_with(|| Entry {
            slot: Arc::default(),
            last_used: 0,
            used_at: Instant::now(),
        });
        entry.last_used = tick;
        entry.used_at = Instant::now();
        entry.slot.clone()
    }

    /// Drops the file's place as its last lease ends with no budget open. A waiter holds
    /// another reference, and nobody can take a new one while the map is locked.
    pub(crate) fn forget_unused(&self, id: &FileId, slot: &Arc<RwLock<Slot>>) {
        let mut entries = self.entries();
        if Arc::strong_count(slot) == 2 {
            entries.map.remove(id);
        }
    }

    /// A number no other scratch part of this run has.
    pub(crate) fn next_part(&self) -> u64 {
        self.parts.fetch_add(1, Ordering::Relaxed)
    }

    /// How many hold or wait for the file's lease now, so a test can line requests up behind
    /// a held one. The map keeps one reference to the slot; the holder and each waiter another.
    pub fn queued(&self, id: &FileId) -> usize {
        let entries = self.entries();
        let slot = entries.map.get(id).map(|entry| &entry.slot);
        slot.map_or(0, |slot| Arc::strong_count(slot).saturating_sub(1))
    }

    /// Closes the least recently used budgets beyond the capacity. One in use is skipped: a
    /// lease of it is held, so its lock is not free.
    pub(crate) async fn close_idle(&self, keep: &FileId) {
        let excess = self.open_count().saturating_sub(self.capacity);
        self.close_some(excess, |id, _| id != keep).await;
    }

    /// Closes the budgets nobody has used for the idle time, and returns how many. Nothing
    /// when no idle time is set. The next use of one opens it again.
    pub async fn close_unused(&self) -> usize {
        let Some(idle_after) = self.idle_after else {
            return 0;
        };
        let now = Instant::now();
        let is_unused = |_: &FileId, entry: &Entry| now.duration_since(entry.used_at) >= idle_after;
        self.close_some(usize::MAX, is_unused).await
    }

    /// Closes up to `most` open budgets that `is_wanted` picks and nobody holds or reads,
    /// least recently used first.
    async fn close_some(&self, most: usize, is_wanted: impl Fn(&FileId, &Entry) -> bool) -> usize {
        let mut idle = Vec::new();
        {
            let entries = self.entries();
            let mut others: Vec<(&FileId, &Entry)> = entries
                .map
                .iter()
                .filter(|(id, entry)| is_wanted(id, entry))
                .collect();
            others.sort_by_key(|(_, entry)| entry.last_used);
            for (id, entry) in others {
                if idle.len() >= most {
                    break;
                }
                match entry.slot.clone().try_write_owned() {
                    Ok(slot) if slot.open.is_some() => {
                        idle.push(Lease::new(self, id.clone(), slot));
                    }
                    _ => {}
                }
            }
        }
        let closed = idle.len();
        for mut lease in idle {
            lease.close().await;
        }
        closed
    }
}
