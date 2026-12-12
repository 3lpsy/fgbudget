use fgbudget_actual_orm::category::{Column, Entity};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::base::{ChangeError, Now, live_category, live_group, tombstone};
use crate::budget::transfer_budgets;
use crate::categories::forward_mappings;

/// Upstream's `deleteCategoryGroup`. With `transfer`, every month's budgets of the group's
/// live categories are added to that category first, and every mapping that led to one of
/// them leads to it. Rows: those budgets and mappings, each category of the group
/// tombstoned (deleted ones again), then the group.
pub async fn delete_category_group<C: ConnectionTrait>(
    db: &C,
    now: Now,
    id: &str,
    transfer: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    let group = live_group(db, id).await?;
    let categories = Entity::find()
        .filter(Column::CatGroup.eq(id))
        .order_by_asc(Column::Id)
        .all(db)
        .await?;
    let mut changes = Vec::new();
    if let Some(transfer) = transfer {
        let target = live_category(db, transfer).await?;
        if target.cat_group.as_deref() == Some(id) {
            return Err(ChangeError::Invalid(
                "the transfer category is in the group",
            ));
        }
        if target.is_income != group.is_income {
            return Err(ChangeError::Refused(
                "cannot transfer between income and expense",
            ));
        }
        let live: Vec<String> = categories
            .iter()
            .filter(|c| c.tombstone == Some(0))
            .map(|c| c.id.clone())
            .collect();
        changes.extend(transfer_budgets(db, now.today, &live, transfer).await?);
        for category in &categories {
            changes.extend(forward_mappings(db, &category.id, transfer).await?);
        }
    }
    for category in &categories {
        changes.push(tombstone("categories", &category.id));
    }
    changes.push(tombstone("category_groups", id));
    Ok(changes)
}
