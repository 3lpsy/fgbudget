use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::mappings::forward_mappings;
use crate::base::{ChangeError, Now, live_category, tombstone};
use crate::budget::transfer_budgets;

/// Upstream's `deleteCategory`. With `transfer` (same kind), an expense category's monthly
/// budgets are added to the target's and every mapping to it leads to the target; its
/// transactions keep their id and show the target through the mapping. Rows: those budgets
/// and mappings, then the category tombstoned.
pub async fn delete_category<C: ConnectionTrait>(
    db: &C,
    now: Now,
    id: &str,
    transfer: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    let category = live_category(db, id).await?;
    let mut changes = Vec::new();
    if let Some(transfer) = transfer {
        if transfer == id {
            return Err(ChangeError::Invalid("a category cannot go into itself"));
        }
        let target = live_category(db, transfer).await?;
        if target.is_income != category.is_income {
            return Err(ChangeError::Refused(
                "cannot transfer between income and expense",
            ));
        }
        if category.is_income != Some(1) {
            let source = [id.to_owned()];
            changes.extend(transfer_budgets(db, now.today, &source, transfer).await?);
        }
        changes.extend(forward_mappings(db, id, transfer).await?);
    }
    changes.push(tombstone("categories", id));
    Ok(changes)
}
