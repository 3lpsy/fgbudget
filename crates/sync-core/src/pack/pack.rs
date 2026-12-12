use std::collections::HashSet;
use std::path::Path;

use fgbudget_actual_file::{
    Clock, DB_FILE, LogMessage, Metadata, OpenMode, SyncState, clear_cache, open, pack_dir,
    write_sync_state,
};
use fgbudget_merkle::Trie;

use crate::apply::logged_timestamps;
use crate::clock::trie_over;
use crate::{Budget, Message, SyncError, sql};

/// Packs the live copy for download so that a client agrees with the server at once: the
/// tables as they are, `messages_crdt` exactly `log`, the trie over exactly `log`, and the
/// server clock's timestamp as `lastSyncedTimestamp`. `log` is the group's whole log, which
/// must be applied already. `scratch` is an empty directory for the copy; the caller removes it.
pub async fn pack(
    budget: &Budget,
    metadata: &Metadata,
    log: Vec<Message>,
    scratch: &Path,
) -> Result<Vec<u8>, SyncError> {
    let applied = logged_timestamps(budget.db()).await?;
    let timestamp = budget.clock().await?.timestamp;
    // A long log takes seconds of CPU to check, hash and encode: off the async threads.
    let (merkle, messages) = tokio::task::spawn_blocking(move || prepared(applied, &log))
        .await
        .map_err(std::io::Error::other)??;
    let clock = Clock { timestamp, merkle };

    // The live copy keeps its own log and clock; the download's are written into a copy.
    tokio::fs::create_dir_all(scratch).await?;
    let path = scratch.join(DB_FILE);
    sql::vacuum_into(budget.db(), &path).await?;
    let copy = open(&path, OpenMode::Scratch).await?;
    sql::drop_indexes(&copy).await?;
    let mut metadata = metadata.clone();
    let state = SyncState {
        messages: &messages,
        clock: &clock,
    };
    write_sync_state(&copy, &mut metadata, &state).await?;
    clear_cache(&copy).await?;
    copy.close().await?;
    metadata.write(scratch).await?;
    Ok(pack_dir(scratch).await?)
}

/// The download's trie and `messages_crdt` rows, in timestamp order. The tables must hold
/// every message the trie counts, or a client that trusts the trie never receives the rest.
fn prepared(applied: Vec<String>, log: &[Message]) -> Result<(Trie, Vec<LogMessage>), SyncError> {
    let applied: HashSet<String> = applied.into_iter().collect();
    let missing = log
        .iter()
        .filter(|message| !applied.contains(&message.timestamp.to_string()))
        .count();
    if missing > 0 {
        return Err(SyncError::LogNotApplied(missing));
    }
    let merkle = trie_over(log.iter().map(|message| &message.timestamp));
    let mut messages = log
        .iter()
        .map(Message::to_log)
        .collect::<Result<Vec<LogMessage>, _>>()?;
    messages.sort_by_key(|message| message.timestamp);
    Ok((merkle, messages))
}
