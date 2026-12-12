use fgbudget_actual_math::{GroupFigures, MonthBudget};
use fgbudget_actual_queries::{budget_months, budget_range};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::months::get::ensure_near;
use fgbudget_handlers::months::{uncategorized_from, uncategorized_spent};
use fgbudget_handlers::reports::spending::{month, positive};
use fgbudget_pseudo_category::PseudoCategory;
use fgbudget_wire::{PlanPointData, SpendingQuery};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_category;

/// One category's month: budgeted against spent for an expense category, nothing against
/// what was received for an income one. A month that does not hold it reads as zeros.
fn point(figures: &MonthBudget, id: &str) -> PlanPointData {
    let (mut budgeted, mut spent) = (0, 0);
    for group in &figures.groups {
        match group {
            GroupFigures::Expense(group) => {
                if let Some(category) = group.categories.iter().find(|c| c.id == id) {
                    (budgeted, spent) = (category.budgeted, positive(category.spent));
                }
            }
            GroupFigures::Income(group) => {
                if let Some(category) = group.categories.iter().find(|c| c.id == id) {
                    spent = category.received;
                }
            }
        }
    }
    PlanPointData {
        month: figures.month.to_string(),
        budgeted,
        spent,
    }
}

/// One category month by month, within the spending report's bounds and computed as it is:
/// from the start of the budget's range, so the months before it began are left out. The
/// Uncategorized pseudo category answers by its reserved id.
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
    let is_pseudo = PseudoCategory::from_id(id).is_some();
    if !is_pseudo {
        ensure_category(live, id).await?;
    }
    let range = budget_range(live, today).await.map_err(read_error)?;
    if to < range.first {
        return Ok(ResponseData::from_data(Vec::new()));
    }
    if is_pseudo {
        // Nothing is budgeted for it; its months are the report's own series.
        let sums = uncategorized_from(budget, range.first, to).await?;
        let shown = from.max(range.first).through(to);
        let points = shown.map(|month| PlanPointData {
            month: month.to_string(),
            budgeted: 0,
            spent: positive(uncategorized_spent(&sums, month)),
        });
        return Ok(ResponseData::from_data(points.collect()));
    }
    let live = budget.db().await?;
    let computed = budget_months(live, range.first, to).await;
    let computed = computed.map_err(read_error)?;
    let shown = computed.iter().filter(|figures| figures.month >= from);
    Ok(ResponseData::from_data(
        shown.map(|figures| point(figures, id)).collect(),
    ))
}
