use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};

use crate::buffer::LogEntry;
use crate::record::Record;

thread_local! {
    static IS_UNFED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work` with this thread's records kept out of the feed. What reads the feed logs its
/// own trouble in here, so a failing store is never fed the news of its own failure.
pub fn unfed<T>(work: impl FnOnce() -> T) -> T {
    let before = IS_UNFED.replace(true);
    let done = work();
    IS_UNFED.set(before);
    done
}

/// The writing end, held by the output. Offering never waits: a full queue drops the record
/// and counts it.
pub(crate) struct FeedSender {
    sender: SyncSender<LogEntry>,
    dropped: Arc<AtomicU64>,
}

impl FeedSender {
    pub(crate) fn offer(&self, record: &Record) {
        if IS_UNFED.get() {
            return;
        }
        // The reader gives each record its own number.
        if let Err(TrySendError::Full(_)) = self.sender.try_send(LogEntry::of(0, record)) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Every record after redaction, queued for one reader that keeps them somewhere lasting.
/// The queue is bounded: while the reader falls behind, new records are dropped and counted.
pub struct Feed {
    receiver: Mutex<Receiver<LogEntry>>,
    dropped: Arc<AtomicU64>,
}

impl Feed {
    pub(crate) fn new(capacity: usize) -> (FeedSender, Self) {
        let (sender, receiver) = sync_channel(capacity.max(1));
        let dropped = Arc::new(AtomicU64::new(0));
        let sender = FeedSender {
            sender,
            dropped: dropped.clone(),
        };
        let receiver = Mutex::new(receiver);
        (sender, Self { receiver, dropped })
    }

    /// Up to `most` queued records, oldest first, without waiting for any.
    pub fn take(&self, most: usize) -> Vec<LogEntry> {
        let Ok(receiver) = self.receiver.lock() else {
            return Vec::new();
        };
        receiver.try_iter().take(most).collect()
    }

    /// How many records were dropped since this was last asked.
    pub fn take_dropped(&self) -> u64 {
        self.dropped.swap(0, Ordering::Relaxed)
    }
}
