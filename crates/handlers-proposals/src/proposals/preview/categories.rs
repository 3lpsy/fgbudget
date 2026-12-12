use fgbudget_actual_math::{GroupFigures, Month};
use fgbudget_actual_queries::{Category, CategoryGroup, category_groups};
use fgbudget_changes::{
    create_category, ensure_month_kept, move_category, new_id, rename_category, set_budget_amount,
};
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_handlers::months::get::ensure_near;
use fgbudget_handlers::months::months_from;
use fgbudget_handlers_categories::delete::move_error;
use fgbudget_wire::ProposalActionData;
use fgbudget_wire_meta::ApiError;

use super::rows::{Preview, Rows, named_row};

async fn groups(budget: &mut OpenBudget<'_>) -> Result<Vec<CategoryGroup>, ApiError> {
    let groups = category_groups(budget.db().await?).await;
    groups.map_err(read_error)
}

fn group<'a>(groups: &'a [CategoryGroup], id: &str) -> Result<&'a CategoryGroup, ApiError> {
    let found = groups.iter().find(|group| group.id == id);
    found.ok_or_else(|| ApiError::not_found("Category group not found"))
}

/// A live category with the group it is in.
pub(crate) fn category<'a>(
    groups: &'a [CategoryGroup],
    id: &str,
) -> Result<(&'a CategoryGroup, &'a Category), ApiError> {
    let all = groups.iter().flat_map(|group| {
        let members = group.categories.iter();
        members.map(move |category| (group, category))
    });
    let found = all.into_iter().find(|(_, category)| category.id == id);
    found.ok_or_else(|| ApiError::not_found("Category not found"))
}

/// The category that follows `id` in its group: where a move back would put it before.
pub(crate) fn follower(group: &CategoryGroup, id: &str) -> Option<String> {
    let mut members = group.categories.iter().skip_while(|member| member.id != id);
    members.nth(1).map(|next| next.id.clone())
}

pub(super) async fn create(
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    (group_id, name): (&str, &str),
) -> Result<Preview, ApiError> {
    let groups = groups(budget).await?;
    let into = group(&groups, group_id)?;
    let planned = create_category(budget.db().await?, &new_id(), name, group_id, false).await;
    planned.map_err(change_error)?;
    let mut rows = Rows::default();
    let change = (None, Some(format!("In {}", into.name)));
    rows.change(named_row("", name.trim()), "New category", change);
    rows.finish(action, format!("Add a category to {}", into.name))
}

pub(super) async fn rename(
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    (id, name): (&str, &str),
) -> Result<Preview, ApiError> {
    let groups = groups(budget).await?;
    let (_, old) = category(&groups, id)?;
    let name = name.trim();
    let planned = rename_category(budget.db().await?, id, name).await;
    planned.map_err(change_error)?;
    let mut rows = Rows::default();
    if old.name != name {
        let change = (Some(old.name.clone()), Some(name.to_owned()));
        rows.change(named_row(id, &old.name), "Name", change);
    }
    rows.finish(action, "Rename a category".to_owned())
}

pub(super) async fn relocate(
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    (id, group_id, before_id): (&str, &str, Option<&str>),
) -> Result<Preview, ApiError> {
    let groups = groups(budget).await?;
    let (from, moved) = category(&groups, id)?;
    let into = group(&groups, group_id)?;
    let planned = move_category(budget.db().await?, id, group_id, before_id).await;
    planned.map_err(move_error)?;
    let place = |group: &CategoryGroup, before: Option<&str>| {
        let next = before.and_then(|id| group.categories.iter().find(|member| member.id == id));
        match next {
            Some(next) => format!("{}, before {}", group.name, next.name),
            None => format!("{}, last", group.name),
        }
    };
    let now = place(from, follower(from, id).as_deref());
    let then = place(into, before_id);
    let mut rows = Rows::default();
    if now != then {
        rows.change(named_row(id, &moved.name), "Place", (Some(now), Some(then)));
    }
    rows.finish(action, format!("Move a category to {}", into.name))
}

/// What an expense category is budgeted in a month, as the month's figures have it.
pub(crate) async fn budgeted(
    budget: &mut OpenBudget<'_>,
    month: Month,
    id: &str,
) -> Result<i64, ApiError> {
    let months = months_from(budget, month, month).await?;
    let groups = months.first().map(|month| month.groups.as_slice());
    let expenses = groups
        .unwrap_or_default()
        .iter()
        .filter_map(|group| match group {
            GroupFigures::Expense(group) => Some(&group.categories),
            GroupFigures::Income(_) => None,
        });
    let found = expenses.flatten().find(|category| category.id == id);
    let found = found.map(|category| category.budgeted);
    found.ok_or_else(|| ApiError::invalid("Only an expense category is budgeted"))
}

pub(crate) fn month_of(text: &str) -> Result<Month, ApiError> {
    let month = text.parse::<Month>();
    month.map_err(|_| ApiError::invalid("A month is written YYYY-MM"))
}

pub(super) async fn set_budgeted(
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    (month, id, amount): (&str, &str, i64),
) -> Result<Preview, ApiError> {
    let month = month_of(month)?;
    let now = budget.now();
    ensure_near(month, now.today, budget.settings().views.months_ahead)?;
    let kept = ensure_month_kept(budget.db().await?, now.today, month).await;
    kept.map_err(change_error)?;
    let groups = groups(budget).await?;
    let (_, named) = category(&groups, id)?;
    let planned = set_budget_amount(budget.db().await?, month, id, amount).await;
    planned.map_err(change_error)?;
    let before = budgeted(budget, month, id).await?;
    let mut rows = Rows::default();
    if before != amount {
        let mut row = named_row(id, &named.name);
        row.date = Some(month.to_string());
        rows.amount(row, "Budgeted", (before, amount));
    }
    let summary = format!(
        "Change what {} is budgeted in {}",
        named.name,
        month_title(month)
    );
    rows.finish(action, summary)
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A month as a person reads it, `November 2026`: a summary is shown as written.
fn month_title(month: Month) -> String {
    let name = MONTH_NAMES.get(month.month().saturating_sub(1) as usize);
    format!("{} {}", name.copied().unwrap_or_default(), month.year())
}
