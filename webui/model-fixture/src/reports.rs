use async_trait::async_trait;
use fgbudget_actual_math::GroupFigures;
use fgbudget_pseudo_category::PseudoCategory;

use crate::backend::FixtureBackend;
use crate::seed::first_month;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, CategorySeries, Month, PlanPoint, ReportApi, SpendingReport, Views,
};

/// What the pretend server answers a history or report longer than its `report_max_months`.
pub(super) fn ensure_span(from: Month, to: Month) -> Outcome {
    let most = Views::default().report_max_months;
    if from > to || to.since(from) >= i32::try_from(most).unwrap_or(i32::MAX) {
        return Err(BackendError::invalid(format!(
            "Choose up to {most} months, oldest first"
        )));
    }
    Ok(())
}

impl State {
    pub fn spending_report(&self, from: Month, to: Month) -> Outcome<SpendingReport> {
        ensure_span(from, to)?;
        let computed = self.compute(to)?;
        // Months before the budget began report as empty.
        let skipped = usize::try_from(from.since(first_month().min(to))).unwrap_or(0);
        let shown: Vec<_> = computed.iter().skip(skipped).collect();
        let mut months = Vec::new();
        let mut month = from.max(first_month().min(to));
        for _ in &shown {
            months.push(month);
            month = month.next();
        }
        let mut categories: Vec<CategorySeries> = Vec::new();
        let mut plan = Vec::new();
        let unfiled = self.unfiled();
        let mut pseudo = CategorySeries {
            category_id: PseudoCategory::Uncategorized.id().to_owned(),
            category_name: PseudoCategory::Uncategorized.name().to_owned(),
            group_name: String::new(),
            spent: Vec::new(),
            pseudo: true,
        };
        for (index, figures) in shown.iter().enumerate() {
            let expense = figures.groups.iter().filter_map(|group| match group {
                GroupFigures::Expense(group) => Some(group),
                GroupFigures::Income(_) => None,
            });
            for group in expense {
                let group_name = self
                    .groups
                    .iter()
                    .find(|row| row.id == group.id)
                    .map(|row| row.name.clone())
                    .unwrap_or_default();
                for category in &group.categories {
                    let position = categories
                        .iter()
                        .position(|series| series.category_id == category.id);
                    let position = position.unwrap_or_else(|| {
                        categories.push(CategorySeries {
                            category_id: category.id.clone(),
                            category_name: self.category_name(&category.id).unwrap_or_default(),
                            group_name: group_name.clone(),
                            spent: vec![0; shown.len()],
                            pseudo: false,
                        });
                        categories.len() - 1
                    });
                    categories[position].spent[index] = -category.spent;
                }
            }
            let without_category = unfiled.get(&months[index]).map_or(0, |month| -month.spent);
            pseudo.spent.push(without_category);
            plan.push(PlanPoint {
                month: months[index],
                budgeted: -figures.summary.total_budgeted,
                spent: -figures.summary.total_spent + without_category,
            });
        }
        categories.push(pseudo);
        categories.retain(|series| series.spent.iter().any(|value| *value != 0));
        categories.sort_by_key(|series| std::cmp::Reverse(series.total()));
        Ok(SpendingReport {
            months,
            categories,
            plan,
        })
    }
}

#[async_trait(?Send)]
impl ReportApi for FixtureBackend {
    async fn spending_report(&self, from: Month, to: Month) -> Outcome<SpendingReport> {
        self.read(|state| state.spending_report(from, to))
    }
}
