use std::collections::HashSet;

use fgbudget_hlc::Timestamp;
use fgbudget_merkle::Trie;
use fgbudget_orm::{DbConnection, sync_merkle, sync_message};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, DbErr, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect, Select, TransactionTrait,
};

use crate::QueryError;
use crate::validate::{ensure, is_id};

/// A `since` is a timestamp or close to one; anything longer is not worth a query.
const MAX_SINCE_BYTES: usize = 128;
/// SQLite binds at most 32766 values a statement; both chunk sizes stay far below.
const LOOKUP_CHUNK: usize = 500;
const INSERT_CHUNK: usize = 1000;

/// One message to log: its timestamp as sent and the envelope's content, never decoded here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp: String,
    pub content: Vec<u8>,
}

/// What an append left: the group's pruned trie as JSON, and how many entries were new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appended {
    pub merkle: String,
    pub inserted: usize,
}

fn ensure_group(group_id: &str) -> Result<(), QueryError> {
    ensure(is_id(group_id), "group id is malformed")
}

/// A group's messages later than `since`, in timestamp order. Both are compared as text, the
/// order every peer sorts by.
pub async fn sync_messages_after<C: ConnectionTrait>(
    db: &C,
    group_id: &str,
    since: &str,
) -> Result<Vec<sync_message::Model>, QueryError> {
    Ok(after(group_id, since)?.all(db).await?)
}

/// The same response as an empty append, if its pruned trie is already stored byte for byte.
pub async fn sync_snapshot(
    db: &DbConnection,
    group_id: &str,
    since: &str,
) -> Result<Option<(Vec<sync_message::Model>, String)>, QueryError> {
    let messages = after(group_id, since)?;
    let txn = db.begin().await?;
    let newer = messages.all(&txn).await?;
    let stored = sync_merkle::Entity::find_by_id(group_id).one(&txn).await?;
    txn.commit().await?;
    let Some(row) = stored else {
        return Ok(None);
    };
    let mut trie = Trie::from_json(&row.merkle).map_err(|_| corrupt_trie())?;
    let canonical = pruned(&mut trie)?;
    Ok((canonical == row.merkle).then_some((newer, canonical)))
}

fn pruned(trie: &mut Trie) -> Result<String, QueryError> {
    trie.prune();
    trie.to_json().map_err(|_| corrupt_trie())
}

/// At most `most` of a group's messages later than `since`, in timestamp order: one page of
/// a log too long to read and decode at once.
pub async fn sync_messages_page<C: ConnectionTrait>(
    db: &C,
    group_id: &str,
    since: &str,
    most: u64,
) -> Result<Vec<sync_message::Model>, QueryError> {
    Ok(after(group_id, since)?.limit(most).all(db).await?)
}

fn after(group_id: &str, since: &str) -> Result<Select<sync_message::Entity>, QueryError> {
    ensure_group(group_id)?;
    ensure(since.len() <= MAX_SINCE_BYTES, "since is too long")?;
    Ok(sync_message::Entity::find()
        .filter(sync_message::Column::GroupId.eq(group_id))
        .filter(sync_message::Column::Timestamp.gt(since))
        .order_by_asc(sync_message::Column::Timestamp))
}

/// A group's whole log, in timestamp order.
pub async fn sync_log<C: ConnectionTrait>(
    db: &C,
    group_id: &str,
) -> Result<Vec<sync_message::Model>, QueryError> {
    sync_messages_after(db, group_id, "").await
}

/// Appends messages to a group's log as upstream does: a timestamp the log already holds is
/// dropped whatever its content, each new one is XORed into the trie, and the pruned trie is
/// stored even when nothing was new. Call it inside one write transaction.
pub async fn append_sync_messages<C: ConnectionTrait>(
    db: &C,
    group_id: &str,
    entries: &[LogEntry],
) -> Result<Appended, QueryError> {
    ensure_group(group_id)?;
    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        let timestamp: Result<Timestamp, _> = entry.timestamp.parse();
        let invalid = QueryError::Invalid("a message timestamp is not canonical");
        parsed.push(timestamp.map_err(|_| invalid)?);
    }
    let mut seen = logged(db, group_id, entries).await?;
    let stored = sync_merkle::Entity::find_by_id(group_id).one(db).await?;
    let mut trie = match &stored {
        Some(row) => Trie::from_json(&row.merkle).map_err(|_| corrupt_trie())?,
        None => Trie::default(),
    };
    let mut fresh = Vec::new();
    for (entry, timestamp) in entries.iter().zip(&parsed) {
        if seen.insert(entry.timestamp.clone()) {
            trie.insert(timestamp);
            fresh.push(sync_message::ActiveModel {
                group_id: Set(group_id.to_owned()),
                timestamp: Set(entry.timestamp.clone()),
                is_encrypted: Set(false),
                content: Set(entry.content.clone()),
            });
        }
    }
    let inserted = fresh.len();
    while !fresh.is_empty() {
        let rest = fresh.split_off(fresh.len().min(INSERT_CHUNK));
        sync_message::Entity::insert_many(fresh)
            .exec_without_returning(db)
            .await?;
        fresh = rest;
    }
    let merkle = pruned(&mut trie)?;
    let row = sync_merkle::ActiveModel {
        group_id: Set(group_id.to_owned()),
        merkle: Set(merkle.clone()),
    };
    if stored.is_some() {
        row.update(db).await?;
    } else {
        row.insert(db).await?;
    }
    Ok(Appended { merkle, inserted })
}

/// Which of the entries' timestamps the group's log already holds.
async fn logged<C: ConnectionTrait>(
    db: &C,
    group_id: &str,
    entries: &[LogEntry],
) -> Result<HashSet<String>, QueryError> {
    let mut found = HashSet::new();
    for chunk in entries.chunks(LOOKUP_CHUNK) {
        let timestamps: Vec<&str> = chunk.iter().map(|entry| entry.timestamp.as_str()).collect();
        let rows: Vec<String> = sync_message::Entity::find()
            .select_only()
            .column(sync_message::Column::Timestamp)
            .filter(sync_message::Column::GroupId.eq(group_id))
            .filter(sync_message::Column::Timestamp.is_in(timestamps))
            .into_tuple()
            .all(db)
            .await?;
        found.extend(rows);
    }
    Ok(found)
}

fn corrupt_trie() -> QueryError {
    QueryError::Db(DbErr::Custom(
        "a sync group's stored merkle trie is unreadable".to_owned(),
    ))
}

/// Drops a group's log and trie: what a reset does to the group a file leaves.
pub async fn delete_sync_group<C: ConnectionTrait>(
    db: &C,
    group_id: &str,
) -> Result<(), QueryError> {
    ensure_group(group_id)?;
    sync_message::Entity::delete_many()
        .filter(sync_message::Column::GroupId.eq(group_id))
        .exec(db)
        .await?;
    sync_merkle::Entity::delete_by_id(group_id).exec(db).await?;
    Ok(())
}

/// The root hash of a group's stored trie: what its whole log hashes to. Zero for a group
/// with no log yet, as an empty trie reads.
pub async fn sync_log_root<C: ConnectionTrait>(db: &C, group_id: &str) -> Result<i32, QueryError> {
    ensure_group(group_id)?;
    let Some(row) = sync_merkle::Entity::find_by_id(group_id).one(db).await? else {
        return Ok(0);
    };
    let trie = Trie::from_json(&row.merkle).map_err(|_| corrupt_trie())?;
    Ok(trie.root_hash())
}
