use fgbudget_webui_component_kit::{Picks, picks, picks_after};
use fgbudget_webui_model::{BudgetMonth, ExpenseGroup};
use fgbudget_webui_money::{amount, rounded, whole};

/// What a sheet over the budget is open on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Open {
    Category(String),
    /// The category's own sheet: its name, group, hiding and deletion.
    EditCategory(String),
    Group(String),
    /// A new category, starting in this group.
    NewCategory(String),
    /// Move budgeted money. A missing side is the month's to budget.
    Move {
        from: Option<String>,
        to: Option<String>,
        amount: i64,
    },
    Goal,
    NewGroup,
    Breakdown,
    Allocation,
}

/// A cell of the month: with cents on every row, or on none.
pub(crate) fn cell(minor: i64, has_cents: bool) -> String {
    if has_cents {
        amount(minor)
    } else {
        whole(minor)
    }
}

/// The six-month average's cell: rounded, not cut, in a month without cents.
pub(crate) fn average_cell(minor: i64, has_cents: bool) -> String {
    if has_cents {
        amount(minor)
    } else {
        rounded(minor)
    }
}

/// The groups the table lists: hidden ones, and hidden categories, only when asked.
pub(crate) fn shown_groups(month: &BudgetMonth, show_hidden: bool) -> Vec<ExpenseGroup> {
    month
        .groups
        .iter()
        .filter(|group| show_hidden || !group.hidden)
        .map(|group| ExpenseGroup {
            categories: group
                .categories
                .iter()
                .filter(|category| show_hidden || !category.hidden)
                .cloned()
                .collect(),
            ..group.clone()
        })
        .collect()
}

pub(crate) fn hidden_count(month: &BudgetMonth) -> usize {
    month
        .groups
        .iter()
        .map(|group| {
            if group.hidden {
                group.categories.len().max(1)
            } else {
                group
                    .categories
                    .iter()
                    .filter(|category| category.hidden)
                    .count()
            }
        })
        .sum()
}

/// The value a select uses for the month's to budget.
pub(crate) const TO_BUDGET: &str = "";

/// Where money can move from or to: to budget first, then every visible category with its
/// balance, so the choice shows what each can spare.
pub(crate) fn places(month: &BudgetMonth) -> Picks {
    let has_cents = month.is_with_cents();
    let to_budget = format!("To budget ({})", cell(month.summary.to_budget, has_cents));
    let shown = month.groups.iter().filter(|group| !group.hidden);
    let categories = picks(shown.flat_map(|group| {
        let listed = group.categories.iter().filter(|category| !category.hidden);
        listed.map(|category| {
            let label = format!("{} ({})", category.name, cell(category.balance, has_cents));
            (group.name.clone(), category.id.clone(), label)
        })
    }));
    picks_after(TO_BUDGET, &to_budget, &categories)
}

/// The best place to cover an overspend of `needed` from: to budget when it has enough,
/// otherwise the category with the most left. `None` when nothing has anything to give.
pub(crate) fn cover_source(
    month: &BudgetMonth,
    category_id: &str,
    needed: i64,
) -> Option<Option<String>> {
    if month.summary.to_budget >= needed {
        return Some(None);
    }
    month
        .groups
        .iter()
        .filter(|group| !group.hidden)
        .flat_map(|group| &group.categories)
        .filter(|category| !category.hidden && category.id != category_id && category.balance > 0)
        .max_by_key(|category| category.balance)
        .map(|category| Some(category.id.clone()))
}

/// A select's value as a side of a move.
pub(crate) fn side(value: &str) -> Option<String> {
    (value != TO_BUDGET).then(|| value.to_owned())
}

/// A month nobody has put money into or given any out of: the first thing a new budget shows.
pub(crate) fn is_untouched(month: &BudgetMonth) -> bool {
    let summary = month.summary;
    summary.total_income == 0
        && summary.from_last_month == 0
        && summary.total_budgeted == 0
        && summary.total_spent == 0
        && summary.to_budget == 0
}

/// The table's class for its widest figure, so a phone's three number columns still hold
/// six-figure amounts with cents: `""`, `"figs-wide"` or `"figs-huge"`. Prefixed, so no page-wide
/// class shares the name.
pub(crate) fn figure_width(month: &BudgetMonth) -> &'static str {
    let has_cents = month.is_with_cents();
    let longest = month
        .groups
        .iter()
        .flat_map(|group| {
            let own = [group.budgeted, group.spent, group.balance];
            let theirs = group
                .categories
                .iter()
                .flat_map(|category| [category.budgeted, category.spent, category.balance]);
            own.into_iter().chain(theirs)
        })
        .chain([month.income.received])
        .map(|minor| cell(minor, has_cents).chars().count())
        .max()
        .unwrap_or(0);
    match longest {
        0..=8 => "",
        9..=10 => "figs-wide",
        _ => "figs-huge",
    }
}
