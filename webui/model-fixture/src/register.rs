use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::state::{State, TxRow};
use fgbudget_webui_model::{Id, SortDirection, Transaction, TransactionQuery, TransactionSort};

pub(super) fn categories(row: &TxRow) -> Vec<Id> {
    row.category_id
        .iter()
        .chain(
            row.splits
                .iter()
                .filter_map(|split| split.category_id.as_ref()),
        )
        .cloned()
        .collect()
}

impl State {
    pub(super) fn category_snapshot(&self) -> BTreeMap<Id, Vec<Id>> {
        self.transactions
            .iter()
            .map(|row| (row.id.clone(), categories(row)))
            .collect()
    }

    pub(super) fn record_categories(&mut self, before: BTreeMap<Id, Vec<Id>>) {
        for row in &self.transactions {
            let current = categories(row);
            if current.is_empty() {
                self.categorized_at.remove(&row.id);
            } else if before.get(&row.id) != Some(&current) {
                self.categorized_at
                    .insert(row.id.clone(), crate::seed::CATEGORY_CHANGE.into());
            }
        }
    }

    pub(super) fn register(&self, query: &TransactionQuery) -> Vec<Transaction> {
        let mut rows = self.sorted_transactions();
        rows.retain(|row| self.is_listed(query, row));
        if query.sort == TransactionSort::Date && query.direction == SortDirection::Desc {
            return rows;
        }
        let direction = |ordering: Ordering| match query.direction {
            SortDirection::Asc => ordering,
            SortDirection::Desc => ordering.reverse(),
        };
        rows.sort_by(|a, b| {
            let order = match query.sort {
                TransactionSort::Date => direction(a.date.cmp(&b.date)),
                TransactionSort::Amount => direction(a.amount.cmp(&b.amount)),
                TransactionSort::CategorizedAt => match (&a.categorized_at, &b.categorized_at) {
                    (Some(a), Some(b)) => direction(a.cmp(b)),
                    (None, Some(_)) => Ordering::Greater,
                    (Some(_), None) => Ordering::Less,
                    (None, None) => Ordering::Equal,
                },
            };
            order.then_with(|| a.id.cmp(&b.id))
        });
        rows
    }
}
