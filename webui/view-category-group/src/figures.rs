//! The month's figures of a group: one row per category and their sums.
use fgbudget_webui_model::{BudgetMonth, CategoryGroup};

/// One category of the group in the month. A figure is `None` until the month loads, or
/// when the month does not hold the category. `spent` is positive for money out; for an
/// income category it is what was received, and nothing is budgeted or left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub id: String,
    pub name: String,
    pub is_hidden: bool,
    pub budgeted: Option<i64>,
    pub spent: Option<i64>,
    pub balance: Option<i64>,
}

impl Row {
    pub fn is_over(&self) -> bool {
        self.balance.is_some_and(|balance| balance < 0)
    }
}

/// The sums of a group's rows, each `None` while no row has that figure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Totals {
    pub budgeted: Option<i64>,
    pub spent: Option<i64>,
    pub balance: Option<i64>,
}

/// The group's categories in its own order, each with what `month` says of it.
pub(crate) fn rows(group: &CategoryGroup, month: Option<&BudgetMonth>) -> Vec<Row> {
    let listed = group.categories.iter();
    let filled = listed.map(|category| {
        let mut row = Row {
            id: category.id.clone(),
            name: category.name.clone(),
            is_hidden: category.hidden,
            budgeted: None,
            spent: None,
            balance: None,
        };
        if group.is_income {
            let mut received = month.into_iter().flat_map(|month| &month.income.categories);
            let found = received.find(|one| one.id == category.id);
            row.spent = found.map(|one| one.received);
        } else if let Some(figures) = month.and_then(|month| month.category(&category.id)) {
            row.budgeted = Some(figures.budgeted);
            row.spent = Some(figures.spent.saturating_neg());
            row.balance = Some(figures.balance);
        }
        row
    });
    filled.collect()
}

fn sum(values: impl Iterator<Item = Option<i64>>) -> Option<i64> {
    let mut found = values.flatten().peekable();
    found.peek()?;
    Some(found.fold(0_i64, i64::saturating_add))
}

/// What the rows add up to.
pub(crate) fn totals(rows: &[Row]) -> Totals {
    Totals {
        budgeted: sum(rows.iter().map(|row| row.budgeted)),
        spent: sum(rows.iter().map(|row| row.spent)),
        balance: sum(rows.iter().map(|row| row.balance)),
    }
}
