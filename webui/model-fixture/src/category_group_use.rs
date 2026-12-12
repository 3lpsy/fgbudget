//! What a category group's page asks: its transactions, what they add up to and its history.
use fgbudget_actual_math::GroupFigures;

use crate::reports::ensure_span;
use crate::seed::first_month;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Month, PlanPoint, Transaction, TransactionQuery, TransactionSummary,
};

impl State {
    /// Whether `category` is one of the group's.
    fn is_in_group(&self, category: Option<&String>, group_id: &str) -> bool {
        let mut rows = self.categories.iter();
        category.is_some_and(|id| rows.any(|row| row.id == *id && row.group_id == group_id))
    }

    /// Whether the list shows `transaction` for `query`: the query's own rule, and its
    /// group, which only the budget can resolve. A split is listed when a part matches.
    pub fn is_listed(&self, query: &TransactionQuery, transaction: &Transaction) -> bool {
        let in_group = query.category_group_id.as_ref().is_none_or(|group| {
            let mut parts = transaction.splits.iter();
            self.is_in_group(transaction.category_id.as_ref(), group)
                || parts.any(|split| self.is_in_group(split.category_id.as_ref(), group))
        });
        in_group && query.is_match(transaction)
    }

    pub fn transaction_summary(&self, query: &TransactionQuery) -> TransactionSummary {
        let listed = self.sorted_transactions();
        let listed: Vec<_> = listed
            .iter()
            .filter(|transaction| self.is_listed(query, transaction))
            .collect();
        let is_narrowed = query.category_id.is_some() || query.category_group_id.is_some();
        let counts = |category: Option<&String>| {
            let in_category = query.category_id.as_ref();
            let in_group = query.category_group_id.as_ref();
            in_category.is_none_or(|id| category == Some(id))
                && in_group.is_none_or(|group| self.is_in_group(category, group))
        };
        let amount = |transaction: &&Transaction| {
            if is_narrowed && transaction.is_split() {
                // Of a split, only the parts in the category or the group count.
                let parts = transaction.splits.iter();
                let parts = parts.filter(|split| counts(split.category_id.as_ref()));
                parts.map(|split| split.amount).sum::<i64>()
            } else {
                transaction.amount
            }
        };
        TransactionSummary {
            count: listed.len() as u64,
            amount: listed.iter().map(amount).sum(),
        }
    }

    /// The sum of the histories of the group's categories, month by month.
    pub fn category_group_history(
        &self,
        id: &str,
        from: Month,
        to: Month,
    ) -> Outcome<Vec<PlanPoint>> {
        if !self.groups.iter().any(|group| group.id == id) {
            return Err(BackendError::NotFound);
        }
        ensure_span(from, to)?;
        let computed = self.compute(to)?;
        // Months before the budget began are left out, as in the report.
        let skipped = usize::try_from(from.since(first_month().min(to))).unwrap_or(0);
        let mut month = from.max(first_month().min(to));
        let mut points = Vec::new();
        for figures in computed.iter().skip(skipped) {
            let (mut budgeted, mut spent) = (0_i64, 0_i64);
            for group in &figures.groups {
                match group {
                    GroupFigures::Expense(group) if group.id == id => {
                        for category in &group.categories {
                            budgeted += category.budgeted;
                            spent -= category.spent;
                        }
                    }
                    GroupFigures::Income(group) if group.id == id => {
                        for category in &group.categories {
                            spent += category.received;
                        }
                    }
                    _ => {}
                }
            }
            points.push(PlanPoint {
                month,
                budgeted,
                spent,
            });
            month = month.next();
        }
        Ok(points)
    }
}
