use std::collections::HashSet;
use std::path::Path;

use fgbudget_actual_file::{
    BudgetFileError, Clock, DB_FILE, Metadata, OpenMode, open, read_clock, write_clock,
};
use fgbudget_hlc::{NodeId, Timestamp};
use sea_orm::{ConnectionTrait, TransactionTrait};

use super::rebuilt::Rebuilt;
use crate::apply::{Origin, apply_in, logged_timestamps, replay_pending};
use crate::clock::{on_node, trie_over};
use crate::{Budget, Message, Schema, SyncError};

/// Builds the live copy from the unpacked blob in `dir`, in one transaction: replays what it
/// deferred, applies the messages of `log` (the group's whole log) it lacks, and takes its clock
/// under the server's node; `metadata.json` then takes the `prefs` changes. `now` is wall time
/// in milliseconds. Migrate a file that is behind first.
pub async fn rebuild(
    dir: &Path,
    log: &[Message],
    node: NodeId,
    now: u64,
) -> Result<(Budget, Rebuilt), SyncError> {
    let db = open(&dir.join(DB_FILE), OpenMode::ReadWrite).await?;
    let schema = Schema::load(&db).await?;

    let txn = db.begin().await?;
    let blob = BlobLog::read(&txn).await?;
    let (stored, is_clock_readable) = match read_clock(&txn).await {
        Ok(clock) => (clock, true),
        // A client starts such a file from a new clock; so does the live copy.
        Err(BudgetFileError::InvalidClock) => (None, false),
        Err(error) => return Err(error.into()),
    };
    let merkle = trie_over(&blob.timestamps);
    let stored_hash = stored.as_ref().map_or(0, |clock| clock.merkle.root_hash());
    let is_blob_trie_sound =
        is_clock_readable && blob.uncanonical == 0 && stored_hash == merkle.root_hash();
    let timestamp = stored.map_or(Timestamp::ZERO, |clock| clock.timestamp);
    let clock = Clock {
        timestamp: on_node(&timestamp, node),
        merkle,
    };
    write_clock(&txn, &clock).await?;

    let replayed = replay_pending(&txn, &schema).await?;
    let applied = apply_in(&txn, &schema, log, Origin::Remote { now }).await?;
    txn.commit().await?;

    if !applied.prefs.is_empty() {
        let mut metadata = Metadata::read(dir).await?;
        for pref in &applied.prefs {
            pref.mirror(&mut metadata);
        }
        metadata.write(dir).await?;
    }
    let rebuilt = Rebuilt {
        applied,
        replayed,
        blob_only: blob.missing_from(log),
        is_blob_trie_sound,
    };
    Ok((Budget::from_parts(db, schema), rebuilt))
}

/// The blob's own `messages_crdt`, as timestamps.
struct BlobLog {
    timestamps: Vec<Timestamp>,
    /// Rows whose timestamp is not the canonical string: no peer of this release wrote them.
    uncanonical: usize,
}

impl BlobLog {
    async fn read<C: ConnectionTrait>(db: &C) -> Result<Self, SyncError> {
        let stored = logged_timestamps(db).await?;
        let timestamps: Vec<Timestamp> = stored
            .iter()
            .filter_map(|timestamp| timestamp.parse().ok())
            .collect();
        Ok(Self {
            uncanonical: stored.len() - timestamps.len(),
            timestamps,
        })
    }

    fn missing_from(&self, log: &[Message]) -> usize {
        let logged: HashSet<Timestamp> = log.iter().map(|message| message.timestamp).collect();
        let unsynced = self
            .timestamps
            .iter()
            .filter(|timestamp| !logged.contains(timestamp));
        unsynced.count() + self.uncanonical
    }
}
