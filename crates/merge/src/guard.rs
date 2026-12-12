use std::collections::HashSet;

use fgbudget_changes::{Now, StoredTransaction, stored_transaction};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::transaction_merge::Kind;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::standing_merges;

use crate::MergeError;
use crate::merge::put_all;

/// Keeps absorbed rows gone: a client that missed the merge writes to a deleted row, never
/// moved to the kept one, and a write that revives it is answered by deleting it again (split
/// apart to get it back). `touched` are the ids a batch named; returns how many rows were
/// deleted again.
pub async fn bury_revived(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    touched: &[String],
) -> Result<usize, MergeError> {
    if touched.is_empty() {
        return Ok(0);
    }
    // Both halves of a linked transfer stay: only a merge leaves a row that must stay gone.
    let absorbed: HashSet<String> = standing_merges(db, &file.id)
        .await?
        .into_iter()
        .filter(|merge| merge.kind == Kind::Merge)
        .map(|merge| merge.absorbed_id)
        .collect();
    let mut revived: Vec<StoredTransaction> = Vec::new();
    {
        let budget = lease.budget(file, now.millis).await?;
        for id in touched.iter().filter(|id| absorbed.contains(*id)) {
            let row = stored_transaction(budget.db(), id).await?;
            if let Some(row) = row.filter(|row| !row.tombstone) {
                revived.push(StoredTransaction {
                    tombstone: true,
                    ..row
                });
            }
        }
    }
    if !revived.is_empty() {
        put_all(lease, file, now, &revived, None).await?;
    }
    Ok(revived.len())
}
