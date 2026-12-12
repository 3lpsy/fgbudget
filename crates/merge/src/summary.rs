use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::transaction_merge::Kind;
use fgbudget_queries::standing_merges;

use crate::MergeError;

#[derive(Debug, Clone, Copy)]
struct Standing {
    count: u32,
    newest: (DateTime<Utc>, Kind),
}

/// The standing merges of a file by kept transaction: how many, and what the newest is.
#[derive(Debug, Clone, Default)]
pub struct MergeSummaries {
    standing: HashMap<String, Standing>,
}

impl MergeSummaries {
    /// The merges that a split-apart of this row would undo: into the row itself, and into
    /// the other half of its transfer.
    pub fn count(&self, id: &str, transfer_id: Option<&str>) -> u32 {
        let of = |id: &str| self.standing.get(id).map_or(0, |found| found.count);
        of(id) + transfer_id.map_or(0, of)
    }

    /// What a split-apart of this row would undo first: the newest of those merges.
    pub fn kind(&self, id: &str, transfer_id: Option<&str>) -> Option<Kind> {
        let of = |id: &str| self.standing.get(id).map(|found| found.newest);
        let newest = [of(id), transfer_id.and_then(of)];
        let newest = newest.into_iter().flatten().max_by_key(|(at, _)| *at);
        newest.map(|(_, kind)| kind)
    }
}

/// Read once per request that lists transactions; the records' snapshots are not loaded.
pub async fn summaries(db: &DbConnection, file_id: &str) -> Result<MergeSummaries, MergeError> {
    let mut standing: HashMap<String, Standing> = HashMap::new();
    for merge in standing_merges(db, file_id).await? {
        let newest = (merge.created_at, merge.kind);
        let found = standing
            .entry(merge.kept_id)
            .or_insert(Standing { count: 0, newest });
        found.count += 1;
        if newest.0 > found.newest.0 {
            found.newest = newest;
        }
    }
    Ok(MergeSummaries { standing })
}
