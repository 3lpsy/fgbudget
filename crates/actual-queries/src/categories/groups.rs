use fgbudget_actual_orm::{category, category_group};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::QueryError;

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub id: String,
    pub name: String,
    /// `categories.cat_group`.
    pub group: String,
    pub is_income: bool,
    pub hidden: bool,
    pub sort_order: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CategoryGroup {
    pub id: String,
    pub name: String,
    pub is_income: bool,
    pub hidden: bool,
    pub sort_order: f64,
    pub categories: Vec<Category>,
}

/// Live groups in the client's order (`is_income`, `sort_order`, `id`), each with its live
/// categories (`sort_order`, `id`). A live category of a deleted group is in none, as in the
/// client. Hidden ones are listed; the flag says so.
pub async fn category_groups<C: ConnectionTrait>(db: &C) -> Result<Vec<CategoryGroup>, QueryError> {
    let groups = live_groups(db).await?;
    let categories = live_categories(db).await?;
    let grouped = groups.into_iter().map(|group| {
        let members = categories
            .iter()
            .filter(|row| row.cat_group.as_deref() == Some(group.id.as_str()))
            .map(|row| Category {
                id: row.id.clone(),
                name: row.name.clone().unwrap_or_default(),
                group: group.id.clone(),
                is_income: row.is_income == Some(1),
                hidden: row.hidden,
                sort_order: row.sort_order.unwrap_or_default(),
            });
        CategoryGroup {
            categories: members.collect(),
            id: group.id,
            name: group.name.unwrap_or_default(),
            is_income: group.is_income == Some(1),
            hidden: group.hidden,
            sort_order: group.sort_order.unwrap_or_default(),
        }
    });
    Ok(grouped.collect())
}

pub(crate) async fn live_groups<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<category_group::Model>, QueryError> {
    use category_group::{Column, Entity};
    Ok(Entity::find()
        .filter(Column::Tombstone.eq(0))
        .order_by_asc(Column::IsIncome)
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

pub(crate) async fn live_categories<C: ConnectionTrait>(
    db: &C,
) -> Result<Vec<category::Model>, QueryError> {
    use category::{Column, Entity};
    Ok(Entity::find()
        .filter(Column::Tombstone.eq(0))
        .order_by_asc(Column::SortOrder)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}
