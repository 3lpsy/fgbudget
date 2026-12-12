use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ProgressBar};
use fgbudget_webui_model::BudgetMonth;
use fgbudget_webui_money::figure;
use fgbudget_webui_provider_backend::use_api;

use crate::logic::Open;

/// The band above the table: to budget and its action, the month's three totals and the
/// savings goal once one is set. The table's action row is where one is set.
#[component]
pub(crate) fn Band(month: BudgetMonth, open: Signal<Option<Open>>) -> Element {
    let mut open = open;
    let can_write = use_api().is_writer();
    let has_cents = month.is_with_cents();
    let summary = month.summary;
    let to_budget = summary.to_budget;
    rsx! {
        section { class: "band", "aria-label": "Month summary",
            div {
                div { class: "lbl", id: "to-budget-label", if to_budget < 0 { "Overbudgeted" } else { "To budget" } }
                button {
                    class: if to_budget < 0 { "fig neg" } else { "fig" },
                    id: "to-budget",
                    r#type: "button",
                    "aria-describedby": "to-budget-label",
                    title: "How this is worked out",
                    onclick: move |_| open.set(Some(Open::Breakdown)),
                    "{figure(to_budget, has_cents)}"
                }
            }
            if can_write {
                Button {
                    is_disabled: to_budget <= 0,
                    onclick: move |_| open.set(Some(Open::Move { from: None, to: None, amount: to_budget.max(0) })),
                    "Assign"
                }
            }
            div { class: "trio",
                div {
                    span { "Income" }
                    "{figure(summary.total_income, has_cents)}"
                }
                div {
                    span { "Budgeted" }
                    "{figure(-summary.total_budgeted, has_cents)}"
                }
                div {
                    span { "Spent" }
                    "{figure(-summary.total_spent, has_cents)}"
                }
            }
            if let Some(goal) = &month.goal {
                button { class: "goal", r#type: "button", disabled: !can_write, onclick: move |_| open.set(Some(Open::Goal)),
                    span {
                        Glyph { icon: Icon::Target, size: IconSize::Small }
                        if goal.saved >= goal.target {
                            " Savings goal met"
                        } else {
                            " Savings goal, {figure(goal.target - goal.saved, has_cents)} to go"
                        }
                    }
                    span {
                        b { "{figure(goal.saved, has_cents)}" }
                        span { class: "faint", " of {figure(goal.target, has_cents)}" }
                    }
                    ProgressBar { percent: goal.percent(), label: "Savings goal" }
                }
            }
        }
    }
}
