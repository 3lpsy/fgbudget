use dioxus::prelude::*;
use fgbudget_webui_component_categories::counted;
use fgbudget_webui_component_icons::{Glyph, Icon};
use fgbudget_webui_component_kit::IconButton;
use fgbudget_webui_component_plots::Sparkline;
use fgbudget_webui_model::{CategoryMove, GroupMove, is_reserved_name};
use fgbudget_webui_money::{amount, rounded, whole};
use fgbudget_webui_sitemap::path;

use crate::open::Open;
use crate::order::{is_step_possible, step};
use crate::rows::{Block, Line};

/// A figure of the list, with cents only when the month has any. Nothing until it loads.
pub(crate) fn cell(value: Option<i64>, has_cents: bool) -> String {
    match value {
        Some(value) if has_cents => amount(value),
        Some(value) => whole(value),
        None => String::new(),
    }
}

/// The marks beside a name. Whether a row is declared is said on its own page, not here.
/// `kind` marks a stored row an Actual client named like the Uncategorized row.
#[component]
fn Marks(is_hidden: bool, has_goal: bool, rules: usize, kind: Option<&'static str>) -> Element {
    rsx! {
        if let Some(kind) = kind {
            span { class: "tag", "{kind}" }
        }
        if is_hidden {
            span { class: "tag", "Hidden" }
        }
        if has_goal {
            span { class: "tag acc", "Goal" }
        }
        if rules == 1 {
            span { class: "tag", "1 rule" }
        } else if rules > 1 {
            span { class: "tag", "{rules} rules" }
        }
    }
}

/// One step up and one step down, for a phone and a keyboard.
#[component]
fn Steps(name: String, can_up: bool, can_down: bool, onstep: EventHandler<bool>) -> Element {
    rsx! {
        button {
            class: "icbtn",
            r#type: "button",
            "aria-label": "Move {name} up",
            title: "Move up",
            disabled: !can_up,
            onclick: move |_| onstep.call(true),
            Glyph { icon: Icon::Up }
        }
        button {
            class: "icbtn",
            r#type: "button",
            "aria-label": "Move {name} down",
            title: "Move down",
            disabled: !can_down,
            onclick: move |_| onstep.call(false),
            Glyph { icon: Icon::Down }
        }
    }
}

/// The column names a wide screen shows over the rows.
#[component]
pub(crate) fn Head() -> Element {
    rsx! {
        div { class: "cgh", "aria-hidden": "true",
            span { "Category" }
            span { class: "n", "Budgeted" }
            span { class: "n", "Spent" }
            span { class: "n", "Balance" }
            span { "6 Mo. Avg" }
            span { class: "n", "Transactions" }
            span {}
        }
    }
}

/// A group's own row: its name, marks and the month's totals. `all` and `seen` are the
/// expense groups in the server's order and on screen.
#[component]
pub(crate) fn GroupRow(
    block: Block,
    all: Vec<String>,
    seen: Vec<String>,
    has_cents: bool,
    is_ordering: bool,
    can_write: bool,
    onplace: EventHandler<(String, GroupMove)>,
    onopen: EventHandler<Open>,
) -> Element {
    let group = &block.group;
    let (id, name) = (group.id.clone(), group.name.clone());
    let is_movable = is_ordering && !group.is_income;
    let (can_up, can_down) = (
        is_step_possible(&seen, &id, true),
        is_step_possible(&seen, &id, false),
    );
    let (step_id, add_id, edit_id) = (id.clone(), id.clone(), id.clone());
    let onstep = move |is_up: bool| {
        if let Some(before_id) = step(&all, &seen, &step_id, is_up) {
            onplace.call((step_id.clone(), GroupMove { before_id }));
        }
    };
    let is_over = block.balance().is_some_and(|balance| balance < 0);
    rsx! {
        div {
            class: if group.hidden { "cg off" } else { "cg" },
            h2 { class: "nm",
                Link { class: "name", to: path::category_group(&id), title: "{group.name}",
                    span { class: "two", "{group.name}" }
                }
                Marks { is_hidden: group.hidden, has_goal: block.has_goal, rules: 0, kind: is_reserved_name(&group.name).then_some("Group") }
            }
            span { class: "n cw", "{cell(block.budgeted(), has_cents)}" }
            span { class: "n cw", "{cell(block.moved(), has_cents)}" }
            span { class: if is_over { "n cw neg" } else { "n cw" }, "{cell(block.balance(), has_cents)}" }
            span { class: "cw" }
            span { class: "cw" }
            div { class: "act",
                if is_movable {
                    Steps { name: name.clone(), can_up, can_down, onstep }
                } else if can_write && !is_ordering {
                    IconButton { icon: Icon::Plus, label: "New category in {name}", onclick: move |_| onopen.call(Open::NewCategory(Some(add_id.clone()))) }
                    IconButton { icon: Icon::Edit, label: "Edit group {name}", onclick: move |_| onopen.call(Open::Group(edit_id.clone())) }
                }
            }
        }
    }
}

/// One category's row. The name leads to its page. `all` and `seen` are its group's
/// categories in the server's order and on screen.
#[component]
pub(crate) fn LineRow(
    line: Line,
    all: Vec<String>,
    seen: Vec<String>,
    is_income: bool,
    has_goal: bool,
    has_cents: bool,
    is_ordering: bool,
    can_write: bool,
    onplace: EventHandler<(String, CategoryMove)>,
    onopen: EventHandler<Open>,
) -> Element {
    let category = &line.category;
    let (id, name, group_id) = (
        category.id.clone(),
        category.name.clone(),
        category.group_id.clone(),
    );
    let (can_up, can_down) = (
        is_step_possible(&seen, &id, true),
        is_step_possible(&seen, &id, false),
    );
    let (step_id, edit_id) = (id.clone(), id.clone());
    let onstep = move |is_up: bool| {
        if let Some(before_id) = step(&all, &seen, &step_id, is_up) {
            let to = CategoryMove {
                group_id: group_id.clone(),
                before_id,
            };
            onplace.call((step_id.clone(), to));
        }
    };
    let used = counted(line.month_count);
    let sub = match (line.moved, line.budgeted) {
        (Some(spent), Some(budgeted)) => format!(
            "Spent {} of {}, {used}",
            cell(Some(spent), has_cents),
            cell(Some(budgeted), has_cents)
        ),
        (Some(received), None) => format!("Received {}, {used}", cell(Some(received), has_cents)),
        _ => used,
    };
    let is_over = line.balance.is_some_and(|balance| balance < 0);
    let months = line.history.len();
    rsx! {
        div {
            class: if category.hidden { "cr off" } else { "cr" },
            Link { class: "nm", to: path::category(&id),
                span { class: "name",
                    span { class: "nmt", "{category.name}" }
                    Marks { is_hidden: category.hidden, has_goal, rules: line.rules, kind: is_reserved_name(&category.name).then_some("Category") }
                }
                span { class: "sub", "{sub}" }
            }
            span { class: "n cw", "{cell(line.budgeted, has_cents)}" }
            span { class: "n cw dim", "{cell(line.moved, has_cents)}" }
            if is_income {
                span { class: "n bal cn", "{cell(line.moved, has_cents)}" }
            } else {
                span { class: if is_over { "n bal neg" } else { "n bal" }, "{cell(line.balance, has_cents)}" }
            }
            span { class: "cw hist",
                if months > 0 {
                    Sparkline { values: line.history.clone(), label: "Spent in each of the last {months} months" }
                    span { class: "n dim", "{line.average().map(rounded).unwrap_or_default()}" }
                }
            }
            span { class: "n cw dim", "{line.month_count}" }
            div { class: "act",
                if is_ordering {
                    Steps { name: name.clone(), can_up, can_down, onstep }
                } else if can_write {
                    IconButton { icon: Icon::Edit, label: "Edit {name}", onclick: move |_| onopen.call(Open::Category(edit_id.clone())) }
                }
            }
        }
    }
}
