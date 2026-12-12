use std::collections::HashMap;

use fgbudget_actual_math::{GroupFigures, Month};
use fgbudget_actual_queries::{budget_range, category_groups};
use fgbudget_extractors::ReadBudget;
use fgbudget_pseudo_category::PseudoCategory;
use fgbudget_wire::{CategorySeriesData, PlanPointData, SpendingQuery, SpendingReportData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::errors::read_error;
use crate::months::get::ensure_near;
use crate::months::{months_from, uncategorized_from, uncategorized_spent};

pub fn month(text: &str) -> Result<Month, ApiError> {
    let parsed = text.parse::<Month>();
    parsed.map_err(|_| ApiError::invalid("A month is written YYYY-MM"))
}

// Spending is stored negative and reported positive; a refund-heavy month reads as zero or less.
pub fn positive(value: i64) -> i64 {
    value.checked_neg().unwrap_or(i64::MAX)
}

/// What each category spent per month, and each month's plan against what happened. Months
/// before the budget began are left out, so the series can be shorter than what was asked.
pub async fn handle(
    budget: &mut ReadBudget<'_>,
    query: SpendingQuery,
) -> Result<ResponseData<SpendingReportData>, ApiError> {
    let (from, to) = (month(&query.from)?, month(&query.to)?);
    let most = budget.settings().views.report_max_months;
    let is_longer = from.through(to).count() > usize::try_from(most).unwrap_or(usize::MAX);
    if from > to || is_longer {
        return Err(ApiError::invalid(format!(
            "A report covers 1 to {most} months, from not after to"
        )));
    }
    let today = budget.now().today;
    // Every month up to `to` is computed, so a far year is refused as the month view refuses it.
    ensure_near(to, today, budget.settings().views.months_ahead)?;
    let live = budget.db().await?;
    let range = budget_range(live, today).await.map_err(read_error)?;
    let mut report = SpendingReportData {
        months: Vec::new(),
        categories: Vec::new(),
        plan: Vec::new(),
    };
    if to < range.first {
        return Ok(ResponseData::from_data(report));
    }
    // Computed from the start of the range, as a client's figures are, then cut to the report.
    let computed = months_from(budget, range.first, to).await?;
    let uncategorized = uncategorized_from(budget, range.first, to).await?;
    let live = budget.db().await?;
    let shown: Vec<_> = computed
        .iter()
        .filter(|month| month.month >= from)
        .collect();
    let mut spent: HashMap<&str, Vec<i64>> = HashMap::new();
    let mut unfiled = Vec::with_capacity(shown.len());
    for (index, month) in shown.iter().enumerate() {
        let without_category = uncategorized_spent(&uncategorized, month.month);
        unfiled.push(positive(without_category));
        report.months.push(month.month.to_string());
        report.plan.push(PlanPointData {
            month: month.month.to_string(),
            budgeted: positive(month.summary.total_budgeted),
            spent: positive(month.summary.total_spent.saturating_add(without_category)),
        });
        for group in &month.groups {
            let GroupFigures::Expense(group) = group else {
                continue;
            };
            for category in &group.categories {
                let series = spent.entry(category.id.as_str());
                series.or_insert_with(|| vec![0; shown.len()])[index] = positive(category.spent);
            }
        }
    }
    for group in category_groups(live).await.map_err(read_error)? {
        for category in group.categories {
            let Some(series) = spent.remove(category.id.as_str()) else {
                continue;
            };
            if series.iter().any(|value| *value != 0) {
                report.categories.push(CategorySeriesData {
                    category_id: category.id,
                    category_name: category.name,
                    group_name: group.name.clone(),
                    spent: series,
                    pseudo: false,
                });
            }
        }
    }
    // The pseudo category is a series like the others, in no group, so the series add up to
    // the plan's spending.
    if unfiled.iter().any(|value| *value != 0) {
        let pseudo = PseudoCategory::Uncategorized;
        report.categories.push(CategorySeriesData {
            category_id: pseudo.id().to_owned(),
            category_name: pseudo.name().to_owned(),
            group_name: String::new(),
            spent: unfiled,
            pseudo: true,
        });
    }
    // Biggest first; the id settles ties so the order does not move between requests.
    report.categories.sort_by(|a, b| {
        let total = |series: &CategorySeriesData| {
            series.spent.iter().fold(0_i64, |t, v| t.saturating_add(*v))
        };
        total(b)
            .cmp(&total(a))
            .then_with(|| a.category_id.cmp(&b.category_id))
    });
    Ok(ResponseData::from_data(report))
}
