use fgbudget_actual_math::{BudgetInput, BudgetRow, Category, Group, HoldRow, Month};
use fgbudget_actual_orm::{zero_budget, zero_budget_month};
use sea_orm::{ConnectionTrait, EntityTrait, QueryOrder};

use super::budget_type::ensure_envelope_budget;
use super::sums::category_month_sums;
use crate::QueryError;
use crate::categories::{live_categories, live_groups};

/// Everything `actual-math` needs for `first` through `last`. `first` should be the start of
/// `budget_range`, since a month's figures carry over from the months before it.
pub async fn budget_input<C: ConnectionTrait>(
    db: &C,
    first: Month,
    last: Month,
) -> Result<BudgetInput, QueryError> {
    ensure_envelope_budget(db).await?;
    let groups = live_groups(db).await?.into_iter().map(|row| Group {
        id: row.id,
        is_income: row.is_income == Some(1),
        hidden: row.hidden,
    });
    let categories = live_categories(db).await?.into_iter().filter_map(|row| {
        Some(Category {
            group: row.cat_group?,
            id: row.id,
            is_income: row.is_income == Some(1),
            hidden: row.hidden,
        })
    });
    let budgets = zero_budget::Entity::find()
        .order_by_asc(zero_budget::Column::Id)
        .all(db)
        .await?;
    let budgets = budgets.into_iter().filter_map(|row| {
        // A row no client could have written (no month or category) adds nothing.
        Some(BudgetRow {
            month: Month::from_yyyymm(row.month?).ok()?,
            category: row.category?,
            amount: row.amount.unwrap_or_default(),
            carryover: row.carryover == Some(1),
        })
    });
    let holds = zero_budget_month::Entity::find()
        .order_by_asc(zero_budget_month::Column::Id)
        .all(db)
        .await?;
    let holds = holds.into_iter().filter_map(|row| {
        Some(HoldRow {
            month: row.id.parse().ok()?,
            buffered: row.buffered.unwrap_or_default(),
        })
    });
    Ok(BudgetInput {
        first_month: first,
        last_month: last,
        groups: groups.collect(),
        categories: categories.collect(),
        budgets: budgets.collect(),
        sums: category_month_sums(db, first, last).await?,
        holds: holds.collect(),
    })
}
