use fgbudget_actual_math::{GroupFigures, MonthBudget};
use fgbudget_actual_queries::{budget_months, budget_range};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::months::get::ensure_near;
use fgbudget_handlers::reports::spending::{month, positive};
use fgbudget_wire::{PlanPointData, SpendingQuery};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_group;

/// One group's month: its categories' points added up, so it is the sum of their histories.
/// An income group has no plan and reads what it received as spent.
fn point(figures: &MonthBudget, id: &str) -> PlanPointData {
    let (mut budgeted, mut spent) = (0_i64, 0_i64);
    for group in &figures.groups {
        match group {
            GroupFigures::Expense(group) if group.id == id => {
                for category in &group.categories {
                    budgeted = budgeted.saturating_add(category.budgeted);
                    spent = spent.saturating_add(positive(category.spent));
                }
            }
            GroupFigures::Income(group) if group.id == id => {
                for category in &group.categories {
                    spent = spent.saturating_add(category.received);
                }
            }
            _ => {}
        }
    }
    PlanPointData {
        month: figures.month.to_string(),
        budgeted,
        spent,
    }
}

/// One group month by month, with the bounds and the computing of a category's history.
pub async fn handle(
    budget: &mut ReadBudget<'_>,
    id: &str,
    query: SpendingQuery,
) -> Result<ResponseData<Vec<PlanPointData>>, ApiError> {
    let (from, to) = (month(&query.from)?, month(&query.to)?);
    let most = budget.settings().views.report_max_months;
    let is_longer = from.through(to).count() > usize::try_from(most).unwrap_or(usize::MAX);
    if from > to || is_longer {
        return Err(ApiError::invalid(format!(
            "A history covers 1 to {most} months, from not after to"
        )));
    }
    let today = budget.now().today;
    ensure_near(to, today, budget.settings().views.months_ahead)?;
    let live = budget.db().await?;
    ensure_group(live, id).await?;
    let range = budget_range(live, today).await.map_err(read_error)?;
    if to < range.first {
        return Ok(ResponseData::from_data(Vec::new()));
    }
    let computed = budget_months(live, range.first, to).await;
    let computed = computed.map_err(read_error)?;
    let shown = computed.iter().filter(|figures| figures.month >= from);
    Ok(ResponseData::from_data(
        shown.map(|figures| point(figures, id)).collect(),
    ))
}
