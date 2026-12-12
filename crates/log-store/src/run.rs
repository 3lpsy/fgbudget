use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fgbudget_logging::{Feed, unfed};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::{LogStore, Retention};

/// How often the queue is written out.
const WRITE_EVERY: Duration = Duration::from_millis(500);
/// The most records one transaction holds.
const BATCH: usize = 1_000;
/// How often the store is pruned, the first time at once.
const PRUNE_EVERY: Duration = Duration::from_secs(600);
/// Writes between two reports of a store that keeps failing: one minute of them.
const REPORT_EVERY_WRITES: u32 = 120;

/// The writer and the pruner while they run. Dropping it stops both, as `shutdown` does,
/// without waiting for them.
pub struct Running {
    stop: watch::Sender<bool>,
    writer: JoinHandle<()>,
    pruner: JoinHandle<()>,
}

impl Running {
    /// Stops pruning, writes out what is still queued and stops.
    pub async fn shutdown(self) {
        let _ = self.stop.send(true);
        let _ = self.pruner.await;
        let _ = self.writer.await;
    }
}

fn now_ms() -> i64 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    since_epoch.map_or(0, |elapsed| {
        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    })
}

/// Writes everything queued, a batch a transaction. A batch that fails is lost: holding it
/// would only fill the queue behind it. `false` when a write failed.
async fn write_out(store: &LogStore, feed: &Feed, failing_for: u32) -> bool {
    loop {
        let batch = feed.take(BATCH);
        if batch.is_empty() {
            return true;
        }
        if let Err(error) = store.write(&batch).await {
            if failing_for.is_multiple_of(REPORT_EVERY_WRITES) {
                // Unfed: the store is never told of its own failure.
                unfed(
                    || tracing::error!(%error, lost = batch.len(), "the log store could not be written"),
                );
            }
            return false;
        }
        if batch.len() < BATCH {
            return true;
        }
    }
}

async fn prune(store: &LogStore, retention: Retention) {
    match store.prune(retention, now_ms()).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "old log records pruned"),
        Err(error) => unfed(|| tracing::error!(%error, "the log store could not be pruned")),
    }
}

/// Starts the store's writer, which drains `feed` twice a second and says when records were
/// dropped because it fell behind, and beside it the pruner, at once and then every ten minutes.
pub fn run(store: Arc<LogStore>, feed: Feed, retention: Retention) -> Running {
    let (stop, mut stopped) = watch::channel(false);
    let pruner = prune_beside(store.clone(), retention, stop.subscribe());
    let writer = tokio::spawn(async move {
        let mut ticks = tokio::time::interval(WRITE_EVERY);
        let mut failing_for = 0_u32;
        loop {
            let is_stopping = tokio::select! {
                _ = ticks.tick() => false,
                _ = stopped.changed() => true,
            };
            if write_out(&store, &feed, failing_for).await {
                failing_for = 0;
            } else {
                failing_for = failing_for.saturating_add(1);
            }
            let dropped = feed.take_dropped();
            if dropped > 0 {
                tracing::warn!(
                    dropped,
                    "log records were dropped: the log store fell behind"
                );
            }
            if is_stopping {
                // What the last lines above queued is written too.
                write_out(&store, &feed, failing_for).await;
                store.close().await;
                return;
            }
        }
    });
    Running {
        stop,
        writer,
        pruner,
    }
}

/// Prunes on its own task: a prune over a large file takes a while, and the writer keeps
/// draining the queue meanwhile, waiting at most one of the prune's short statements.
fn prune_beside(
    store: Arc<LogStore>,
    retention: Retention,
    mut stopped: watch::Receiver<bool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(PRUNE_EVERY);
        loop {
            tokio::select! {
                _ = ticks.tick() => {}
                _ = stopped.changed() => return,
            }
            // A stop ends a prune between statements; each one commits on its own.
            tokio::select! {
                () = prune(&store, retention) => {}
                _ = stopped.changed() => return,
            }
        }
    })
}
