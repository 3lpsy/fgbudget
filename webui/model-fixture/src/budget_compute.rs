//! Every month's figures from the fixture's rows, computed by the same crate the server uses.
use fgbudget_actual_math as math;

use crate::seed::first_month;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{BackendError, Month};

fn math_month(month: Month) -> Outcome<math::Month> {
    math::Month::from_yyyymm(month.yyyymm()).map_err(|_| BackendError::invalid("Not a month"))
}

impl State {
    /// Every month from the fixture's first through `last`, in order.
    pub fn compute(&self, last: Month) -> Outcome<Vec<math::MonthBudget>> {
        let first = first_month().min(last);
        let mut sums = Vec::new();
        let mut add = |date: fgbudget_webui_model::Date, category: &Option<String>, amount: i64| {
            if let (Some(category), Ok(month)) = (category, math_month(date.month())) {
                sums.push((month, category.clone(), amount));
            }
        };
        for transaction in &self.transactions {
            let on_budget = self
                .accounts
                .iter()
                .any(|account| account.id == transaction.account_id && account.on_budget);
            if !on_budget {
                continue;
            }
            if transaction.splits.is_empty() {
                add(
                    transaction.date,
                    &transaction.category_id,
                    transaction.amount,
                );
            }
            for split in &transaction.splits {
                add(transaction.date, &split.category_id, split.amount);
            }
        }
        // actual-math wants one row per category and month.
        sums.sort();
        let mut rows: Vec<math::SumRow> = Vec::new();
        for (month, category, amount) in sums {
            match rows.last_mut() {
                Some(row) if row.month == month && row.category == category => row.amount += amount,
                _ => rows.push(math::SumRow {
                    month,
                    category,
                    amount,
                }),
            }
        }
        let mut budgets = Vec::new();
        for cell in &self.budgets {
            budgets.push(math::BudgetRow {
                month: math_month(cell.month)?,
                category: cell.category_id.clone(),
                amount: cell.amount,
                carryover: cell.carryover,
            });
        }
        let input = math::BudgetInput {
            first_month: math_month(first)?,
            last_month: math_month(last)?,
            groups: self
                .groups
                .iter()
                .map(|group| math::Group {
                    id: group.id.clone(),
                    is_income: group.is_income,
                    hidden: group.hidden,
                })
                .collect(),
            categories: self
                .categories
                .iter()
                .map(|category| math::Category {
                    id: category.id.clone(),
                    group: category.group_id.clone(),
                    is_income: self.is_income_category(&category.id),
                    hidden: category.hidden,
                })
                .collect(),
            budgets,
            sums: rows,
            holds: self
                .holds
                .iter()
                .filter(|(month, _)| *month <= last)
                .map(|(month, buffered)| {
                    Ok(math::HoldRow {
                        month: math_month(*month)?,
                        buffered: *buffered,
                    })
                })
                .collect::<Outcome<_>>()?,
        };
        math::compute(&input).map_err(|error| BackendError::Unavailable(error.to_string()))
    }
}
