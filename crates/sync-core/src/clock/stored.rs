use fgbudget_actual_file::{Clock, read_clock, write_clock};
use fgbudget_hlc::{NodeId, Timestamp};
use fgbudget_merkle::Trie;
use sea_orm::ConnectionTrait;

use crate::SyncError;

/// The stored clock. `Budget::open` and `rebuild` guarantee there is one.
pub(crate) async fn load_clock<C: ConnectionTrait>(db: &C) -> Result<Clock, SyncError> {
    read_clock(db).await?.ok_or(SyncError::NoClock)
}

/// Gives the budget a clock on the server's node: a new one at time zero with an empty trie,
/// as a client makes on first load, or the stored one under the server's node id, as a client
/// renames the clock of a file it downloaded.
pub(crate) async fn ensure_clock<C: ConnectionTrait>(
    db: &C,
    node: NodeId,
) -> Result<(), SyncError> {
    let clock = match read_clock(db).await? {
        Some(clock) if clock.timestamp.node() == node => return Ok(()),
        Some(clock) => Clock {
            timestamp: on_node(&clock.timestamp, node),
            merkle: clock.merkle,
        },
        None => Clock {
            timestamp: on_node(&Timestamp::ZERO, node),
            merkle: Trie::default(),
        },
    };
    Ok(write_clock(db, &clock).await?)
}

/// The same instant on another node. The time is already in range, so this cannot fail.
pub(crate) fn on_node(timestamp: &Timestamp, node: NodeId) -> Timestamp {
    Timestamp::new(timestamp.millis(), timestamp.counter(), node).unwrap_or(*timestamp)
}

/// The pruned trie over a set of timestamps, as a peer holding exactly those messages has it.
pub(crate) fn trie_over<'a>(timestamps: impl IntoIterator<Item = &'a Timestamp>) -> Trie {
    let mut trie = Trie::default();
    for timestamp in timestamps {
        trie.insert(timestamp);
    }
    trie.prune();
    trie
}
