//! One month as the budget page shows it, from the computed figures.
use fgbudget_actual_math as math;

use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, BudgetMonth, ExpenseCategory, ExpenseGroup, IncomeCategory, IncomeGroup, Month,
    MonthSummary, SavingsGoal, Views,
};

/// How many months of history a month's average looks back over: the server's default.
fn average_months() -> usize {
    usize::try_from(Views::default().average_months).unwrap_or(usize::MAX)
}

impl State {
    pub fn budget_month(&self, month: Month) -> Outcome<BudgetMonth> {
        // As the server bounds it, which also bounds the work.
        let ahead = i32::try_from(Views::default().months_ahead).unwrap_or(i32::MAX);
        if month.since(crate::seed::clock().today.month()) > ahead {
            return Err(BackendError::invalid("That month is too far ahead"));
        }
        let months = self.compute(month)?;
        let (current, earlier) = months.split_last().ok_or(BackendError::NotFound)?;
        let history: Vec<&math::ExpenseCategory> = earlier
            .iter()
            .rev()
            .take(average_months())
            .flat_map(|month| &month.groups)
            .filter_map(|group| match group {
                math::GroupFigures::Expense(group) => Some(&group.categories),
                math::GroupFigures::Income(_) => None,
            })
            .flatten()
            .collect();
        let history_months = i64::try_from(earlier.len().min(average_months()))
            .unwrap_or(1)
            .max(1);
        let previous = earlier.last();
        let previous_spent = |id: &str| {
            previous
                .into_iter()
                .flat_map(|month| &month.groups)
                .filter_map(|group| match group {
                    math::GroupFigures::Expense(group) => {
                        group.categories.iter().find(|category| category.id == id)
                    }
                    math::GroupFigures::Income(_) => None,
                })
                .map(|category| category.spent)
                .sum::<i64>()
        };
        let average_spent = |id: &str| {
            history
                .iter()
                .filter(|category| category.id == id)
                .map(|category| category.spent)
                .sum::<i64>()
                / history_months
        };
        let name_of = |id: &str| self.category_name(id).unwrap_or_default();
        let group_name = |id: &str| {
            self.groups
                .iter()
                .find(|group| group.id == id)
                .map(|group| group.name.clone())
                .unwrap_or_default()
        };
        let mut income = IncomeGroup {
            id: String::new(),
            name: String::new(),
            received: 0,
            categories: Vec::new(),
        };
        let mut groups = Vec::new();
        for group in &current.groups {
            match group {
                math::GroupFigures::Income(group) => {
                    income = IncomeGroup {
                        id: group.id.clone(),
                        name: group_name(&group.id),
                        received: group.received,
                        categories: group
                            .categories
                            .iter()
                            .map(|category| IncomeCategory {
                                id: category.id.clone(),
                                name: name_of(&category.id),
                                hidden: category.hidden,
                                received: category.received,
                            })
                            .collect(),
                    };
                }
                math::GroupFigures::Expense(group) => {
                    let categories: Vec<ExpenseCategory> = group
                        .categories
                        .iter()
                        .map(|category| ExpenseCategory {
                            id: category.id.clone(),
                            name: name_of(&category.id),
                            hidden: category.hidden,
                            budgeted: category.budgeted,
                            spent: category.spent,
                            balance: category.balance,
                            carryover: category.carryover,
                            previous_spent: previous_spent(&category.id),
                            average_spent: average_spent(&category.id),
                        })
                        .collect();
                    groups.push(ExpenseGroup {
                        id: group.id.clone(),
                        name: group_name(&group.id),
                        hidden: group.hidden,
                        budgeted: group.budgeted,
                        spent: group.spent,
                        balance: group.balance,
                        previous_spent: categories
                            .iter()
                            .map(|category| category.previous_spent)
                            .sum(),
                        average_spent: categories
                            .iter()
                            .map(|category| category.average_spent)
                            .sum(),
                        categories,
                    });
                }
            }
        }
        let summary = current.summary;
        let goal = self.goal.as_ref().and_then(|(group_id, target)| {
            let group = groups.iter().find(|group| group.id == *group_id)?;
            Some(SavingsGoal {
                group_id: group_id.clone(),
                target: *target,
                saved: group.budgeted,
            })
        });
        let uncategorized = self.uncategorized(month, earlier.len(), average_months());
        Ok(BudgetMonth {
            month,
            uncategorized: uncategorized.clone(),
            summary: MonthSummary {
                total_income: summary.total_income,
                from_last_month: summary.from_last_month,
                income_available: summary.income_available,
                last_month_overspent: summary.last_month_overspent,
                total_budgeted: summary.total_budgeted,
                for_next_month: summary.for_next_month,
                held: summary.held,
                to_budget: summary.to_budget,
                total_spent: summary.total_spent + uncategorized.spent,
                total_balance: summary.total_balance,
            },
            goal,
            income,
            groups,
        })
    }
}
