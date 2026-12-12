use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{AmountInput, Balance, IconButton, Tag, Tone};
use fgbudget_webui_model::{
    BudgetMonth, ExpenseCategory, ExpenseGroup, Month, MonthCategoryPatch, is_reserved_name,
};
use fgbudget_webui_money::{is_fractional, parse, plain};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::logic::{Open, average_cell, cell, cover_source};

/// The cell being edited: the category, the text as typed and whether it failed to parse.
pub(crate) type Editing = Signal<Option<(String, String, bool)>>;

/// The column headings. They stick under the top of the page while the table scrolls.
#[component]
pub(crate) fn Head(previous: Month) -> Element {
    rsx! {
        div { class: "th", role: "row",
            span { role: "columnheader", "Category" }
            span { class: "n", role: "columnheader", "Budgeted" }
            span { class: "n", role: "columnheader", "Spent" }
            span { class: "n", role: "columnheader", "Balance" }
            span { class: "n hist", role: "columnheader", "{previous.name()}" }
            span { class: "n hist", role: "columnheader", "6 mo average" }
        }
    }
}

/// A group's line with its sums, and its categories unless it is collapsed.
#[component]
pub(crate) fn GroupRows(
    group: ExpenseGroup,
    month: BudgetMonth,
    is_collapsed: bool,
    ontoggle: EventHandler<String>,
    open: Signal<Option<Open>>,
    editing: Editing,
) -> Element {
    let mut open = open;
    let has_cents = month.is_with_cents();
    let over = group.overspent_count();
    let is_goal = month
        .goal
        .as_ref()
        .is_some_and(|goal| goal.group_id == group.id);
    let (toggle_id, sheet_id) = (group.id.clone(), group.id.clone());
    let can_write = use_api().is_writer();
    rsx! {
        div { class: "tg", role: "row",
            span { class: "nm", role: "rowheader",
                button {
                    class: "icbtn",
                    r#type: "button",
                    "aria-expanded": "{!is_collapsed}",
                    "aria-label": if is_collapsed { "Show {group.name}" } else { "Hide {group.name}" },
                    onclick: move |_| ontoggle.call(toggle_id.clone()),
                    Glyph { icon: Icon::Down, size: IconSize::Small }
                }
                Link { class: "name trunc", to: path::category_group(&group.id), title: "{group.name}",
                    span { class: "two", "{group.name}" }
                }
                if over > 0 {
                    // A phone shows the count alone, so the name beside it is never cut for it.
                    Tag { tone: Tone::Negative,
                        "{over}"
                        span { class: "wide-only", " over" }
                    }
                }
                if is_goal {
                    Tag { tone: Tone::Accent, "Goal" }
                }
                if group.hidden {
                    Tag { "Hidden" }
                }
                // A stored group an Actual client gave the pseudo category's name.
                if is_reserved_name(&group.name) {
                    Tag { "Group" }
                }
                if can_write {
                    span { class: "gedit",
                        IconButton { icon: Icon::Edit, label: "Edit group {group.name}", onclick: move |_| open.set(Some(Open::Group(sheet_id.clone()))) }
                    }
                }
            }
            span { class: "tf",
                span { class: "n", role: "cell", "{cell(group.budgeted, has_cents)}" }
                span { class: "n", role: "cell", "{cell(-group.spent, has_cents)}" }
                span { class: "n", role: "cell", "{cell(group.balance, has_cents)}" }
                span { class: "n hist", role: "cell", "{cell(-group.previous_spent, has_cents)}" }
                span { class: "n hist", role: "cell", "{average_cell(-group.average_spent, has_cents)}" }
            }
        }
        if !is_collapsed {
            for category in group.categories.iter() {
                CategoryRow { key: "{category.id}", category: category.clone(), month: month.clone(), open, editing }
            }
        }
    }
}

/// One category: its name opens its sheet, its budgeted amount edits in place, and an
/// overspent balance offers to be covered.
#[component]
fn CategoryRow(
    category: ExpenseCategory,
    month: BudgetMonth,
    open: Signal<Option<Open>>,
    editing: Editing,
) -> Element {
    let api = use_api();
    let (mut open, mut editing) = (open, editing);
    let can_write = api.is_writer();
    let has_cents = month.is_with_cents();
    let is_over = category.is_overspent();
    let edit = editing().filter(|(id, ..)| *id == category.id);
    let (id, name, budgeted, shown_month) = (
        category.id.clone(),
        category.name.clone(),
        category.budgeted,
        month.month,
    );
    let commit = move |()| {
        // Enter and the blur that follows both land here; only the first finds the cell open.
        let Some((editing_id, text, _)) = editing
            .peek()
            .clone()
            .filter(|(editing_id, ..)| *editing_id == id)
        else {
            return;
        };
        match parse(&text) {
            Ok(amount) if amount >= 0 => {
                editing.set(None);
                if amount != budgeted {
                    let (backend, category_id) = (api.backend(), editing_id);
                    let patch = MonthCategoryPatch {
                        budgeted: Some(amount),
                        carryover: None,
                    };
                    api.act(
                        format!(
                            "Budgeted {} for {name}",
                            cell(amount, is_fractional(amount))
                        ),
                        async move {
                            backend
                                .update_month_category(shown_month, &category_id, patch)
                                .await
                        },
                    );
                }
            }
            _ => editing.set(Some((editing_id, text, true))),
        }
    };
    let (start_id, sheet_id, cover_id, input_id) = (
        category.id.clone(),
        category.id.clone(),
        category.id.clone(),
        category.id.clone(),
    );
    let source = cover_source(&month, &category.id, -category.balance);
    let state = if is_over {
        "tr hot"
    } else if category.hidden {
        "tr off"
    } else if edit.is_some() {
        "tr sel"
    } else {
        "tr"
    };
    rsx! {
        div { class: state, role: "row",
            span { class: "nm", role: "rowheader",
                button { class: "name trunc", r#type: "button", onclick: move |_| open.set(Some(Open::Category(sheet_id.clone()))),
                    "{category.name}"
                }
                if is_over && can_write {
                    button {
                        class: "tag neg cover",
                        r#type: "button",
                        "aria-label": "Cover {category.name}",
                        onclick: move |_| {
                            open.set(Some(Open::Move {
                                from: source.clone().flatten(),
                                to: Some(cover_id.clone()),
                                amount: -category.balance,
                            }))
                        },
                        "Cover"
                    }
                }
                if category.carryover {
                    Tag { "Carries" }
                }
                // A stored category an Actual client gave the pseudo category's name.
                if is_reserved_name(&category.name) {
                    Tag { "Category" }
                }
            }
            if let Some((_, text, is_invalid)) = edit {
                AmountInput {
                    id: "budget-{category.id}",
                    value: text,
                    label: "Budgeted for {category.name}",
                    is_cell: true,
                    is_invalid,
                    is_focused: true,
                    oninput: move |text| editing.set(Some((input_id.clone(), text, false))),
                    oncommit: commit,
                    oncancel: move |()| editing.set(None),
                }
            } else {
                button {
                    class: "n bud",
                    r#type: "button",
                    role: "cell",
                    disabled: !can_write,
                    "aria-label": "Budgeted for {category.name}: {cell(category.budgeted, has_cents)}. Edit",
                    onclick: move |_| editing.set(Some((start_id.clone(), plain(budgeted), false))),
                    "{cell(category.budgeted, has_cents)}"
                }
            }
            span { class: if category.spent == 0 { "n spent zero" } else { "n spent" }, role: "cell", "{cell(-category.spent, has_cents)}" }
            span { role: "cell", class: "n",
                Balance { minor: category.balance, has_cents }
            }
            span { class: "n hist", role: "cell", "{cell(-category.previous_spent, has_cents)}" }
            span { class: "n hist", role: "cell", "{average_cell(-category.average_spent, has_cents)}" }
        }
    }
}
