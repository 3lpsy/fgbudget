use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fgbudget_changes::{Now, StoredTransaction, stored_transaction};
use fgbudget_merge_policy::{Snapshot, undo, unlink};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::transaction_merge::Kind;
use fgbudget_orm::{DbConnection, file, transaction_merge};
use fgbudget_queries::{MergeRecord, list_merges_into};

use crate::MergeError;
use crate::load::Accounts;
use crate::merge::put_all;

/// What a split-apart left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitApart {
    pub kept_id: String,
    /// The transaction that came back, under the id it had.
    pub restored_id: String,
    /// False when the kept row was deleted since the merge: it stays deleted.
    pub is_kept_live: bool,
}

/// The newest standing merge into a row or into the other half of its transfer: a merge
/// made across accounts is recorded on the half it was made in, and the two come apart in
/// the reverse of the order they were made.
async fn latest(
    db: &DbConnection,
    file_id: &str,
    row: Option<&StoredTransaction>,
    id: &str,
) -> Result<transaction_merge::Model, MergeError> {
    let mut found = list_merges_into(db, file_id, id).await?;
    if let Some(half) = row.and_then(|row| row.transfer_id.as_ref()) {
        found.extend(list_merges_into(db, file_id, half).await?);
    }
    found
        .into_iter()
        .max_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)))
        .ok_or(MergeError::NotFound("merge"))
}

/// Splits the newest merge into `id` apart under the file's lease, newest first, even on a
/// kept row deleted since: the absorbed row is back, the kept one keeps only its later edits,
/// and the pair is remembered as different. A linked transfer, asked by either half, leaves
/// both plain rows.
pub async fn split_apart(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    at: DateTime<Utc>,
    id: &str,
    by: Option<String>,
) -> Result<SplitApart, MergeError> {
    let (record, snapshot, targets, is_kept_live) = {
        let budget = lease.budget(file, now.millis).await?;
        let asked = stored_transaction(budget.db(), id).await?;
        let record = latest(db, &file.id, asked.as_ref(), id).await?;
        let snapshot: Snapshot =
            serde_json::from_str(&record.snapshot).map_err(|_| MergeError::Snapshot)?;
        let rows = snapshot.kept.rows().chain(snapshot.absorbed.rows());
        let mut current = HashMap::new();
        for known in rows.chain(&snapshot.after) {
            if let Some(row) = stored_transaction(budget.db(), &known.id).await? {
                current.insert(row.id.clone(), row);
            }
        }
        let hidden = current
            .values()
            .filter(|row| row.tombstone)
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>();
        if let Some(group) = &file.group_id
            && fgbudget_queries::has_ignored_members(db, &file.id, group, &hidden).await?
        {
            return Err(MergeError::Conflict(
                "Restore the ignored transaction before undoing its merge.",
            ));
        }
        // A linked transfer comes apart into its two rows; a merge gives the absorbed one back.
        let targets = match Kind::parse(&record.kind) {
            Some(Kind::Transfer) => unlink(&snapshot, &current)?,
            _ => undo(&snapshot, &current)?,
        };
        let accounts = Accounts::load(budget.db()).await?;
        accounts.ensure_open(targets.iter().filter(|row| !row.tombstone))?;
        let kept = current.get(&record.kept_id);
        let is_kept_live = kept.is_some_and(|row| !row.tombstone);
        (record, snapshot, targets, is_kept_live)
    };
    let removed_peer = Kind::parse(&record.kind) == Some(Kind::Transfer)
        && snapshot.absorbed_is_virtual
        && targets
            .iter()
            .any(|r| r.id == record.absorbed_id && r.tombstone);
    let done = if removed_peer {
        SplitApart {
            kept_id: record.absorbed_id.clone(),
            restored_id: record.kept_id.clone(),
            is_kept_live: false,
        }
    } else {
        SplitApart {
            kept_id: record.kept_id.clone(),
            restored_id: record.absorbed_id.clone(),
            is_kept_live,
        }
    };
    // The record names the pair, which is remembered as distinct in the same commit.
    let split = MergeRecord::split(record, by, at)?;
    put_all(lease, file, now, &targets, Some(split)).await?;
    Ok(done)
}
