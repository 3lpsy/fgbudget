use chrono::{DateTime, Utc};
use fgbudget_changes::{Now, stored_transaction};
use fgbudget_open_budgets::Lease;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{delete_distinct_of, delete_merges, list_merges_before};

use crate::MergeError;

/// Retention: deletes a file's merge records made before `older_than` whose two rows are
/// both gone from the budget, deleted or never there, with what was remembered about them.
/// A record with a live row stays however old it is: it can still be split apart, and a
/// split one still says the pair is not the same.
pub async fn prune_merges(
    db: &DbConnection,
    lease: &mut Lease<'_>,
    file: &file::Model,
    now: Now,
    older_than: DateTime<Utc>,
) -> Result<u64, MergeError> {
    let old = list_merges_before(db, &file.id, older_than).await?;
    if old.is_empty() {
        return Ok(0);
    }
    let mut records = Vec::new();
    let mut rows = Vec::new();
    {
        let budget = lease.budget(file, now.millis).await?;
        for record in old {
            let mut is_gone = true;
            for id in [&record.kept_id, &record.absorbed_id] {
                let row = stored_transaction(budget.db(), id).await?;
                is_gone &= row.is_none_or(|row| row.tombstone);
            }
            if is_gone {
                rows.extend([record.kept_id, record.absorbed_id]);
                records.push(record.id);
            }
        }
    }
    delete_distinct_of(db, &file.id, &rows).await?;
    Ok(delete_merges(db, &records).await?)
}
