use std::collections::HashSet;

use fgbudget_actual_queries::transaction;
use fgbudget_changes::delete_transaction;
use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_handlers::lookup::Lookup;
use fgbudget_orm::DbConnection;
use fgbudget_wire::BulkSkipReason;
use fgbudget_wire_meta::ApiError;

use super::plan::Planned;
use super::target::Target;

/// Plans the delete of each row as the single delete makes it: a split with its parts, a
/// transfer with its other half, and neither while that other half is reconciled.
pub(super) async fn plan_delete(
    live: &DbConnection,
    targets: &[Target],
    lookup: &Lookup,
) -> Result<Planned, ApiError> {
    let mut planned = Planned::default();
    // Other halves this request already deletes: naming both sides deletes the pair once.
    let mut gone: HashSet<String> = HashSet::new();
    for target in targets {
        let row = match target.open_row(lookup) {
            Ok(row) => row,
            Err(reason) => {
                planned.skip(&target.id, reason);
                continue;
            }
        };
        if gone.contains(&row.id) {
            planned.applied += 1;
            continue;
        }
        let legs = std::iter::once(row).chain(&row.subtransactions);
        let halves: Vec<&str> = legs.filter_map(|leg| leg.transfer_id.as_deref()).collect();
        let mut is_locked = false;
        for other in &halves {
            let half = transaction(live, other).await.map_err(read_error)?;
            is_locked |= half.is_some_and(|half| half.reconciled);
        }
        if is_locked {
            planned.skip(&target.id, BulkSkipReason::Reconciled);
            continue;
        }
        let changes = delete_transaction(live, &row.id).await;
        planned.changes.extend(changes.map_err(change_error)?);
        planned.filed.push(row.id.clone());
        gone.extend(halves.into_iter().map(str::to_owned));
        planned.applied += 1;
    }
    Ok(planned)
}
