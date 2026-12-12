use std::collections::HashMap;

use fgbudget_activity::{Activity, jobs};
use fgbudget_actual_math::Month;
use fgbudget_actual_queries::{Category, category_groups, category_usage};
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_orm::declared_row::{Kind, Model};
use fgbudget_queries::list_declared_rows;
use fgbudget_wire::{CategoryUsageData, CategoryUsageQuery, CategoryUseData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::accounts::count;
use fgbudget_handlers::errors::read_error;

/// Whether this server applies declared budgets: its `declared` job is on exactly when a
/// declared directory is configured. Without one, records a past setup left mark nothing.
fn is_declaring(activity: &Activity) -> bool {
    let listed = activity.jobs();
    let mut declared = listed.iter().filter(|job| job.name == jobs::DECLARED);
    declared.any(|job| job.is_enabled)
}

/// The record of each row of a kind that a declared key stands for, by row id.
fn by_row(rows: &[Model], kind: Kind) -> HashMap<&str, &Model> {
    let of_kind = rows.iter().filter(|row| row.kind == kind && !row.removed);
    of_kind.map(|row| (row.row_id.as_str(), row)).collect()
}

/// Whether a person gave the category another name, group or visibility than the declaration
/// last applied. The next apply keeps it so. Its place among its siblings is not compared.
fn is_diverged(record: &Model, category: &Category, groups: &HashMap<&str, &Model>) -> bool {
    let is_renamed = |applied: &String| *applied != category.name;
    let is_moved = |applied: &String| {
        let group = groups.get(category.group.as_str());
        group.is_none_or(|group| group.key != *applied)
    };
    record.applied_name.as_ref().is_some_and(is_renamed)
        || record.applied_group.as_ref().is_some_and(is_moved)
        || record
            .applied_hidden
            .is_some_and(|hidden| hidden != category.hidden)
}

/// How many transactions each live category has, in `month` and in all, which categories and
/// groups a declared key stands for, and which of those a person changed since. The marks
/// follow the stored record, not the files.
pub async fn handle(
    db: &DbConnection,
    activity: &Activity,
    budget: &mut ReadBudget<'_>,
    query: CategoryUsageQuery,
) -> Result<ResponseData<CategoryUsageData>, ApiError> {
    let month = query.month.parse::<Month>();
    let month = month.map_err(|_| ApiError::invalid("A month is written YYYY-MM"))?;
    let declared = if is_declaring(activity) {
        list_declared_rows(db, &budget.file().id).await?
    } else {
        Vec::new()
    };
    let declared_categories = by_row(&declared, Kind::Category);
    let declared_groups = by_row(&declared, Kind::Group);
    let groups = category_groups(budget.db().await?)
        .await
        .map_err(read_error)?;
    let counts = async |live: &DbConnection| category_usage(live, month).await.map_err(read_error);
    let used = budget
        .remembered(format!("category-usage:{month}"), counts)
        .await?;
    let mut usage = CategoryUsageData {
        month: month.to_string(),
        categories: Vec::new(),
        declared_group_ids: Vec::new(),
        diverged_group_ids: Vec::new(),
    };
    for group in groups {
        for category in group.categories {
            let counts = used.get(&category.id).copied().unwrap_or_default();
            let record = declared_categories.get(category.id.as_str());
            usage.categories.push(CategoryUseData {
                month_count: count(counts.in_month),
                total_count: count(counts.total),
                declared: record.is_some(),
                diverged: record
                    .is_some_and(|record| is_diverged(record, &category, &declared_groups)),
                category_id: category.id,
            });
        }
        if let Some(record) = declared_groups.get(group.id.as_str()) {
            let is_renamed = |applied: &String| *applied != group.name;
            if record.applied_name.as_ref().is_some_and(is_renamed) {
                usage.diverged_group_ids.push(group.id.clone());
            }
            usage.declared_group_ids.push(group.id);
        }
    }
    Ok(ResponseData::from_data(usage))
}
