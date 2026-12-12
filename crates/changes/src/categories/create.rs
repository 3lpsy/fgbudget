use fgbudget_actual_orm::category::{Column, Entity, Model};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::base::{
    ChangeError, ensure_free_name, ensure_id, ensure_name, flag, insert, live_group, number, text,
    update,
};
use crate::sort::{Ordered, shove};

/// The live categories of a group in display order.
pub(super) async fn group_categories<C: ConnectionTrait>(
    db: &C,
    group: &str,
) -> Result<Vec<Model>, ChangeError> {
    Ok(Entity::find()
        .filter(Column::CatGroup.eq(group))
        .filter(Column::Tombstone.eq(0))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

/// Upstream refuses a second live category of the same name in a group, case aside.
pub(super) async fn ensure_unique<C: ConnectionTrait>(
    db: &C,
    group: &str,
    name: &str,
    own: Option<&str>,
) -> Result<(), ChangeError> {
    let wanted = name.to_uppercase();
    let clash = group_categories(db, group)
        .await?
        .into_iter()
        .any(|category| {
            Some(category.id.as_str()) != own
                && category
                    .name
                    .is_some_and(|name| name.to_uppercase() == wanted)
        });
    if clash {
        return Err(ChangeError::Refused(
            "the group has a category with this name",
        ));
    }
    Ok(())
}

pub(super) fn ordered(categories: Vec<Model>) -> Vec<Ordered> {
    let item = |c: Model| Ordered {
        sort_order: c.sort_order.unwrap_or_default(),
        id: c.id,
    };
    categories.into_iter().map(item).collect()
}

/// Upstream's `insertCategory`: the name trimmed, first in its group, income when the group
/// is. Rows: the categories shoved to make room, the category's `name`, `cat_group`,
/// `is_income`, `hidden` and `sort_order`, and its `category_mapping` to itself.
pub async fn create_category<C: ConnectionTrait>(
    db: &C,
    id: &str,
    name: &str,
    group: &str,
    hidden: bool,
) -> Result<Vec<Change>, ChangeError> {
    ensure_id(id)?;
    let name = name.trim();
    ensure_name(name)?;
    ensure_free_name(name, None)?;
    let parent = live_group(db, group).await?;
    ensure_unique(db, group, name, None).await?;
    let siblings = ordered(group_categories(db, group).await?);
    let first = siblings.first().map(|c| c.id.clone());
    let place = shove(&siblings, first.as_deref());
    let mut changes: Vec<Change> = place
        .updates
        .into_iter()
        .map(|(id, order)| update("categories", &id, vec![("sort_order", number(order))]))
        .collect();
    let columns = vec![
        ("name", text(name)),
        ("cat_group", text(group)),
        ("is_income", flag(parent.is_income == Some(1))),
        ("hidden", flag(hidden)),
        ("sort_order", number(place.sort_order)),
    ];
    changes.push(insert("categories", id, columns));
    changes.push(insert(
        "category_mapping",
        id,
        vec![("transferId", text(id))],
    ));
    Ok(changes)
}
