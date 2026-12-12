use dioxus::prelude::*;
use fgbudget_webui_component_categories::{DECLARED, EDITED_HERE};
use fgbudget_webui_component_icons::{Glyph, Icon};
use fgbudget_webui_component_kit::{Button, ButtonKind, IconButton};
use fgbudget_webui_model::{CategoryGroup, Month};
use fgbudget_webui_money::figure;
use fgbudget_webui_provider_backend::{use_api, use_last_month};

use crate::figures::Totals;

/// One step up and one step down among the expense groups.
#[component]
fn Steps(name: String, can_up: bool, can_down: bool, onstep: EventHandler<bool>) -> Element {
    rsx! {
        button {
            class: "icbtn",
            id: "cgroup-up",
            r#type: "button",
            "aria-label": "Move {name} up",
            title: "Move up",
            disabled: !can_up,
            onclick: move |_| onstep.call(true),
            Glyph { icon: Icon::Up }
        }
        button {
            class: "icbtn",
            id: "cgroup-down",
            r#type: "button",
            "aria-label": "Move {name} down",
            title: "Move down",
            disabled: !can_down,
            onclick: move |_| onstep.call(false),
            Glyph { icon: Icon::Down }
        }
    }
}

/// The page's top: which group this is, the month shown and what its categories add up to,
/// and what someone who may write can do with the group.
#[component]
pub(crate) fn Head(
    group: CategoryGroup,
    month: Month,
    totals: Totals,
    has_cents: bool,
    is_declared: bool,
    is_edited: bool,
    can_up: bool,
    can_down: bool,
    onedit: EventHandler<()>,
    onadd: EventHandler<()>,
    onstep: EventHandler<bool>,
) -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let last_month = use_last_month();
    let kind = if group.is_income { "Income" } else { "Expense" };
    let money = |value: Option<i64>| {
        value
            .map(|value| figure(value, has_cents))
            .unwrap_or_default()
    };
    let is_over = totals.balance.is_some_and(|balance| balance < 0);
    let (budget, spent, left) = (
        money(totals.budgeted),
        money(totals.spent),
        money(totals.balance),
    );
    rsx! {
        section { class: "band catd", "aria-label": "{group.name}",
            div {
                div { class: "lbl", "{kind}" }
                h1 { class: "cattl", id: "cgroup-name",
                    "{group.name}"
                    if group.hidden {
                        span { class: "tag", "Hidden" }
                    }
                    if is_declared {
                        span { class: "tag acc", title: DECLARED, "Declared" }
                    }
                    if is_declared && is_edited {
                        span { class: "tag", title: EDITED_HERE, "Edited here" }
                    }
                }
            }
            div { class: "catm",
                IconButton { icon: Icon::Left, label: "Previous month", onclick: move |_| api.set_month(month.previous()) }
                span { id: "cgroup-month", "aria-live": "polite", "{month.title()}" }
                IconButton { icon: Icon::Right, label: "Next month", disabled: month >= last_month, onclick: move |_| api.set_month(month.next()) }
            }
            div { class: "trio",
                if group.is_income {
                    div {
                        span { "Received" }
                        span { id: "cgroup-received", "{spent}" }
                    }
                } else {
                    div {
                        span { "Budgeted" }
                        span { id: "cgroup-budget", "{budget}" }
                    }
                    div {
                        span { "Spent" }
                        span { id: "cgroup-spent", "{spent}" }
                    }
                    div { class: if is_over { "neg" },
                        span { "Balance" }
                        span { id: "cgroup-balance", "{left}" }
                    }
                }
            }
        }
        if can_write {
            div { class: "acts catn gpa",
                Button { kind: ButtonKind::Quiet, icon: Icon::Edit, onclick: move |_| onedit.call(()), "Edit group" }
                Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| onadd.call(()), "New category" }
                if !group.is_income {
                    Steps { name: group.name.clone(), can_up, can_down, onstep }
                }
            }
        }
    }
}
