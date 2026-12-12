use fgbudget_actual_queries::{Category, CategoryGroup, category_groups};
use fgbudget_orm::DbConnection;
use fgbudget_wire::{CategoryData, CategoryGroupData};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::errors::read_error;

pub(crate) fn category_data(category: Category) -> CategoryData {
    CategoryData {
        id: category.id,
        group_id: category.group,
        name: category.name,
        hidden: category.hidden,
    }
}

pub(crate) fn group_data(group: CategoryGroup) -> CategoryGroupData {
    CategoryGroupData {
        id: group.id,
        name: group.name,
        is_income: group.is_income,
        hidden: group.hidden,
        categories: group.categories.into_iter().map(category_data).collect(),
    }
}

/// Refuses a category the groups do not list: an unknown one, a deleted one, or one whose
/// group is deleted.
pub(crate) async fn ensure_category(live: &DbConnection, id: &str) -> Result<(), ApiError> {
    let groups = category_groups(live).await.map_err(read_error)?;
    let mut categories = groups.iter().flat_map(|group| &group.categories);
    if categories.any(|category| category.id == id) {
        Ok(())
    } else {
        Err(ApiError::not_found("Category not found"))
    }
}

/// Refuses a group the groups do not list: an unknown one or a deleted one.
pub(crate) async fn ensure_group(live: &DbConnection, id: &str) -> Result<(), ApiError> {
    let groups = category_groups(live).await.map_err(read_error)?;
    if groups.iter().any(|group| group.id == id) {
        Ok(())
    } else {
        Err(ApiError::not_found("Category group not found"))
    }
}
