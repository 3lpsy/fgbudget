use std::collections::BTreeSet;

use fgbudget_actual_queries::{Transaction, transaction};
use fgbudget_handlers::errors::read_error;
use fgbudget_orm::DbConnection;
use fgbudget_wire_meta::ApiError;

pub(super) const CHANGED: &str = "This transaction group changed in another client. Review its linked rows in Actual before restoring.";

fn add(ids: &mut BTreeSet<String>, row: &Transaction) -> Result<(), ApiError> {
    if row.reconciled {
        return Err(ApiError::conflict(
            "A transaction in this group is reconciled. Unlock it in Actual before ignoring it.",
        ));
    }
    ids.insert(row.id.clone());
    Ok(())
}

/// Start at a whole transaction. A split's own parts and their standalone transfer peers
/// belong to the same operation. Never pull an unrelated split into the group.
pub(super) async fn members(
    db: &DbConnection,
    root: &Transaction,
) -> Result<BTreeSet<String>, ApiError> {
    let mut ids = BTreeSet::new();
    for row in std::iter::once(root).chain(&root.subtransactions) {
        add(&mut ids, row)?;
        if let Some(peer) = &row.transfer_id {
            let other = transaction(db, peer)
                .await
                .map_err(read_error)?
                .ok_or_else(|| {
                    ApiError::conflict(
                        "A linked transfer is missing. Repair its link in Actual first.",
                    )
                })?;
            if other.transfer_id.as_ref() != Some(&row.id) || other.id == row.id {
                return Err(ApiError::conflict(
                    "The transfer link is inconsistent. Repair its link in Actual first.",
                ));
            }
            if other.is_parent || other.is_child {
                return Err(ApiError::conflict(
                    "This transfer belongs to another split. Open that split to ignore it with its parts, or separate the transfer first.",
                ));
            }
            add(&mut ids, &other)?;
        }
    }
    if ids.len() > fgbudget_queries::MAX_IDS {
        return Err(ApiError::conflict(
            "The split has too many linked rows to ignore together.",
        ));
    }
    Ok(ids)
}
