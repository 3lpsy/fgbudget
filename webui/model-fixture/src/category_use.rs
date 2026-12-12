//! What the Categories page asks beyond the lists: order, use, history and the top payees.
use fgbudget_actual_math::GroupFigures;

use crate::reports::ensure_span;
use crate::seed::first_month;
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{
    BackendError, CategoryMove, CategoryUsage, CategoryUse, Date, GroupMove, Month, PlanPoint,
    TopPayee,
};

/// The rows the pretend server's configuration declares: the bills, which a household writes
/// down once and rarely changes.
const DECLARED_GROUP: &str = "group-bills";
const DECLARED_CATEGORIES: [&str; 5] = [
    "cat-rent",
    "cat-utilities",
    "cat-internet",
    "cat-phone",
    "cat-insurance",
];

const MOST_PAYEES: usize = 10;

fn count(rows: impl Iterator<Item = impl Sized>) -> u32 {
    u32::try_from(rows.count()).unwrap_or(u32::MAX)
}

fn is_in(row: &TxRow, category_id: &str) -> bool {
    row.category_id.as_deref() == Some(category_id)
        || row
            .splits
            .iter()
            .any(|split| split.category_id.as_deref() == Some(category_id))
}

impl State {
    pub fn move_category(&mut self, id: &str, to: &CategoryMove) -> Outcome {
        let at = self.categories.iter().position(|row| row.id == id);
        let at = at.ok_or(BackendError::NotFound)?;
        let group = self.groups.iter().find(|group| group.id == to.group_id);
        let group = group.ok_or(BackendError::NotFound)?;
        if group.is_income != self.is_income_category(id) {
            return Err(BackendError::invalid(
                "Choose a group of the same kind, income or expense",
            ));
        }
        let is_sibling = |before: &String| {
            let rows = &self.categories;
            before != id
                && rows
                    .iter()
                    .any(|row| row.id == *before && row.group_id == to.group_id)
        };
        if to
            .before_id
            .as_ref()
            .is_some_and(|before| !is_sibling(before))
        {
            return Err(BackendError::invalid(
                "Choose another category of that group to go before",
            ));
        }
        let mut row = self.categories.remove(at);
        row.group_id = to.group_id.clone();
        let rows = &self.categories;
        let place = match &to.before_id {
            Some(before) => rows.iter().position(|other| other.id == *before),
            None => rows
                .iter()
                .rposition(|other| other.group_id == to.group_id)
                .map(|last| last + 1),
        };
        let place = place.unwrap_or(rows.len());
        self.categories.insert(place, row);
        Ok(())
    }

    pub fn move_category_group(&mut self, id: &str, to: &GroupMove) -> Outcome {
        let is_income = |wanted: &str| {
            let found = self.groups.iter().find(|group| group.id == wanted);
            found
                .map(|group| group.is_income)
                .ok_or(BackendError::NotFound)
        };
        let before_income = to.before_id.as_deref().map(is_income).transpose()?;
        if is_income(id)? || before_income == Some(true) {
            return Err(BackendError::invalid("The income group keeps its place"));
        }
        if to.before_id.as_deref() == Some(id) {
            return Err(BackendError::invalid("A group cannot go before itself"));
        }
        let at = self.groups.iter().position(|group| group.id == id);
        let row = self.groups.remove(at.ok_or(BackendError::NotFound)?);
        let place = to
            .before_id
            .as_ref()
            .and_then(|before| self.groups.iter().position(|group| group.id == *before));
        self.groups.insert(place.unwrap_or(self.groups.len()), row);
        Ok(())
    }

    pub fn category_usage(&self, month: Month) -> CategoryUsage {
        let groups = self.category_groups();
        let categories = groups.iter().flat_map(|group| &group.categories);
        let used = categories.map(|category| {
            let rows = || {
                self.transactions
                    .iter()
                    .filter(|row| is_in(row, &category.id))
            };
            CategoryUse {
                category_id: category.id.clone(),
                month_count: count(rows().filter(|row| row.date.month() == month)),
                total_count: count(rows()),
                declared: DECLARED_CATEGORIES.contains(&category.id.as_str()),
                // One declared category was changed by hand, so the mark has a row to show on.
                diverged: DECLARED_CATEGORIES
                    .get(1)
                    .is_some_and(|id| *id == category.id),
            }
        });
        let declared_group = self.groups.iter().any(|group| group.id == DECLARED_GROUP);
        CategoryUsage {
            month,
            categories: used.collect(),
            declared_group_ids: declared_group
                .then(|| DECLARED_GROUP.to_owned())
                .into_iter()
                .collect(),
            diverged_group_ids: Vec::new(),
        }
    }

    pub fn category_history(&self, id: &str, from: Month, to: Month) -> Outcome<Vec<PlanPoint>> {
        if self.category_name(id).is_none() {
            return Err(BackendError::NotFound);
        }
        ensure_span(from, to)?;
        let computed = self.compute(to)?;
        // Months before the budget began are left out, as in the report.
        let skipped = usize::try_from(from.since(first_month().min(to))).unwrap_or(0);
        let mut month = from.max(first_month().min(to));
        let mut points = Vec::new();
        for figures in computed.iter().skip(skipped) {
            let (mut budgeted, mut spent) = (0, 0);
            for group in &figures.groups {
                match group {
                    GroupFigures::Expense(group) => {
                        for category in group.categories.iter().filter(|c| c.id == id) {
                            (budgeted, spent) = (category.budgeted, -category.spent);
                        }
                    }
                    GroupFigures::Income(group) => {
                        for category in group.categories.iter().filter(|c| c.id == id) {
                            spent = category.received;
                        }
                    }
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

    pub fn category_top_payees(
        &self,
        id: &str,
        from: Option<Date>,
        to: Option<Date>,
    ) -> Outcome<Vec<TopPayee>> {
        if self.category_name(id).is_none() {
            return Err(BackendError::NotFound);
        }
        let in_range = |row: &&TxRow| {
            from.is_none_or(|from| row.date >= from) && to.is_none_or(|to| row.date <= to)
        };
        let mut found: Vec<TopPayee> = Vec::new();
        for row in self.transactions.iter().filter(in_range) {
            let own = (row.category_id.as_deref() == Some(id)).then_some(row.amount);
            let parts = row.splits.iter();
            let parts = parts.filter(|split| split.category_id.as_deref() == Some(id));
            for amount in own.into_iter().chain(parts.map(|split| split.amount)) {
                let at = found.iter().position(|one| one.payee_id == row.payee_id);
                let at = at.unwrap_or_else(|| {
                    let transfer = row.transfer_account_id.as_deref();
                    let name = match &row.payee_id {
                        Some(payee) => self.payee_name(payee),
                        None => transfer.and_then(|account| self.account_name(account)),
                    };
                    found.push(TopPayee {
                        payee_id: row.payee_id.clone(),
                        payee_name: name.unwrap_or_default(),
                        count: 0,
                        amount: 0,
                    });
                    found.len() - 1
                });
                found[at].count += 1;
                found[at].amount += amount;
            }
        }
        found.sort_by(|a, b| {
            let by_amount = b.amount.abs().cmp(&a.amount.abs());
            by_amount.then_with(|| a.payee_name.cmp(&b.payee_name))
        });
        found.truncate(MOST_PAYEES);
        Ok(found)
    }
}
