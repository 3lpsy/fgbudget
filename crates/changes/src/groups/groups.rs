use fgbudget_actual_orm::category_group::{Column, Entity, Model};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::base::{
    ChangeError, ensure_free_name, ensure_id, ensure_name, flag, insert, live_group, number, text,
    update,
};
use crate::sort::{Ordered, SORT_INCREMENT, shove};

const TABLE: &str = "category_groups";

async fn live_groups<C: ConnectionTrait>(db: &C) -> Result<Vec<Model>, ChangeError> {
    Ok(Entity::find()
        .filter(Column::Tombstone.eq(0))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

/// Upstream refuses a second live group of the same name, case aside.
async fn ensure_unique<C: ConnectionTrait>(
    db: &C,
    name: &str,
    own: Option<&str>,
) -> Result<(), ChangeError> {
    let wanted = name.to_uppercase();
    let clash = live_groups(db).await?.into_iter().any(|group| {
        Some(group.id.as_str()) != own
            && group.name.is_some_and(|name| name.to_uppercase() == wanted)
    });
    if clash {
        return Err(ChangeError::Refused(
            "a category group with this name exists",
        ));
    }
    Ok(())
}

/// Upstream's `insertCategoryGroup`. Rows: `name`, `is_income`, `hidden` and a `sort_order`
/// after the last live group.
pub async fn create_category_group<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
    is_income: bool,
    hidden: bool,
) -> Result<Vec<Change>, ChangeError> {
    ensure_id(id)?;
    ensure_name(name)?;
    ensure_free_name(name, None)?;
    ensure_unique(db, name, None).await?;
    let last = live_groups(db)
        .await?
        .into_iter()
        .map(|g| g.sort_order.unwrap_or_default());
    // The last by sort order, then id, as upstream picks it; not the last in display order.
    let last = last.fold(None, |max: Option<f64>, order| {
        Some(max.map_or(order, |m| m.max(order)))
    });
    let columns = vec![
        ("name", text(name)),
        ("is_income", flag(is_income)),
        ("hidden", flag(hidden)),
        ("sort_order", number(last.unwrap_or(0.0) + SORT_INCREMENT)),
    ];
    Ok(vec![insert(TABLE, id, columns)])
}

/// Rows: the group's `name`.
pub async fn rename_category_group<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
) -> Result<Vec<Change>, ChangeError> {
    ensure_name(name)?;
    let group = live_group(db, id).await?;
    ensure_free_name(name, group.name.as_deref())?;
    ensure_unique(db, name, Some(id)).await?;
    Ok(vec![update(TABLE, id, vec![("name", text(name))])])
}

/// Rows: the group's `hidden`.
pub async fn set_category_group_hidden<C: ConnectionTrait>(
    db: &C,
    id: &str,
    hidden: bool,
) -> Result<Vec<Change>, ChangeError> {
    live_group(db, id).await?;
    Ok(vec![update(TABLE, id, vec![("hidden", flag(hidden))])])
}

/// Upstream's `moveCategoryGroup`: before `before`, or last when none. Rows: the groups
/// shoved to make room, then the group's `sort_order`.
pub async fn move_category_group<C: ConnectionTrait>(
    db: &C,
    id: &str,
    before: Option<&str>,
) -> Result<Vec<Change>, ChangeError> {
    live_group(db, id).await?;
    if let Some(before) = before {
        if before == id {
            return Err(ChangeError::Invalid("a group cannot go before itself"));
        }
        live_group(db, before).await?;
    }
    let ordered: Vec<Ordered> = live_groups(db)
        .await?
        .into_iter()
        .map(|g| Ordered {
            sort_order: g.sort_order.unwrap_or_default(),
            id: g.id,
        })
        .collect();
    let place = shove(&ordered, before);
    let mut changes: Vec<Change> = place
        .updates
        .into_iter()
        .map(|(group, order)| update(TABLE, &group, vec![("sort_order", number(order))]))
        .collect();
    changes.push(update(
        TABLE,
        id,
        vec![("sort_order", number(place.sort_order))],
    ));
    Ok(changes)
}
