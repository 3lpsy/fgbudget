use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Segmented, Sheet, TextInput, options};
use fgbudget_webui_model::{BudgetMonth, ExpenseGroup};
use fgbudget_webui_money::{figure, is_fractional, style};

use crate::distribution::{Distribution, share};

fn cash(value: i64) -> String {
    figure(value, is_fractional(value))
}

fn percent(value: i64, total: i64) -> String {
    if total == 0 || value < 0 {
        return "—".into();
    }
    let tenths = share(value, total, 1000);
    match (value, tenths % 10) {
        (1.., _) if tenths == 0 => format!("<0{}1%", style().decimal_mark()),
        (_, 0) => format!("{}%", tenths / 10),
        (_, fraction) => format!("{}{}{fraction}%", tenths / 10, style().decimal_mark()),
    }
}

#[component]
pub(crate) fn AllocationSheet(month: BudgetMonth, onclose: EventHandler<()>) -> Element {
    let mut categories = use_signal(|| false);
    let mut search = use_signal(String::new);
    let distribution = Distribution::new(&month.groups);
    let total = distribution.positive;
    let negative = distribution.adjustment;
    let to_budget = month.summary.to_budget;
    rsx! {
        Sheet { title: "Budget breakdown", close_label: "Close", onclose,
            div { class: "allocation-view",
                p { class: "allocation-month", "{month.month.title()}" }
                Segmented { label: "Allocation detail",
                    options: options([("groups", "Groups"), ("categories", "All categories")]),
                    value: if categories() { "categories" } else { "groups" },
                    onchange: move |key| categories.set(key == "categories"),
                }
                if total == 0 {
                    p { class: "allocation-empty", "No positive allocations this month." }
                }
                if categories() {
                    TextInput { id: "allocation-search", label: "Find a category or group", placeholder: "Find a category or group", kind: "search", value: search(), oninput: move |text| search.set(text) }
                    CategoryBars { groups: month.groups.clone(), query: search(), total }
                } else {
                    div { class: "allocation-groups",
                        if total > 0 {
                            div { class: "allocation-donut", "aria-hidden": "true",
                                svg { view_box: "0 0 100 100",
                                    for (index, group) in distribution.groups.iter().enumerate().filter(|(_, g)| g.amount > 0) {
                                        circle { key: "{group.id}", class: "slice tone-{index % 6}", cx: "50", cy: "50", r: "42", "pathLength": "100000",
                                            "stroke-dasharray": "{group.end - group.start} 100000", "stroke-dashoffset": "-{group.start}", transform: "rotate(-90 50 50)" }
                                    }
                                }
                                div { span { "Allocated" } strong { "{cash(total)}" } }
                            }
                        }
                        ul { class: "allocation-list", "aria-label": "Allocation by group",
                            for (index, group) in distribution.groups.iter().enumerate() {
                                li { key: "{group.id}",
                                    span { class: "alloc-name", i { class: "alloc-swatch tone-{index % 6}" } "{group.name}"
                                        if group.hidden { small { " · Hidden" } }
                                    }
                                    b { "{cash(group.amount)}" } span { class: "alloc-rate", "{percent(group.amount, total)}" }
                                }
                            }
                        }
                    }
                }
                dl { class: "allocation-summary",
                    if negative < 0 {
                        div { dt { "Positive allocations" } dd { "{cash(total)}" } }
                        div { dt { "Negative adjustments" } dd { "{cash(negative)}" } }
                    }
                    div { dt { "Net allocated" } dd { "{cash(total + negative)}" } }
                    div { dt { if to_budget < 0 { "Overbudgeted" } else { "To budget" } } dd { "{cash(to_budget)}" } }
                }
                if negative < 0 {
                    p { class: "dim", "Percentages use positive allocations. Negative category amounts reduce the net allocated." }
                }
            }
        }
    }
}

#[component]
fn CategoryBars(groups: Vec<ExpenseGroup>, query: String, total: i64) -> Element {
    let query = query.trim().to_lowercase();
    let mut rows: Vec<_> = groups
        .iter()
        .flat_map(|g| g.categories.iter().map(move |c| (g, c)))
        .filter(|(g, c)| {
            c.name.to_lowercase().contains(&query) || g.name.to_lowercase().contains(&query)
        })
        .collect();
    rows.sort_by_key(|(_, c)| std::cmp::Reverse(c.budgeted));
    rsx! {
        if rows.is_empty() {
            p { class: "allocation-empty", "No matching categories." }
        }
        ul { class: "allocation-list allocation-bars", "aria-label": "Allocation by category",
            for (group, cat) in rows {
                li { key: "{cat.id}",
                    span { class: "alloc-name", "{cat.name}"
                        small { "{group.name}" if cat.hidden || group.hidden { " · Hidden" } }
                    }
                    b { "{cash(cat.budgeted)}" } span { class: "alloc-rate", "{percent(cat.budgeted, total)}" }
                    if cat.budgeted > 0 {
                        svg { class: "rank-bar", view_box: "0 0 10000 2", "preserveAspectRatio": "none", "aria-hidden": "true",
                            rect { width: "{share(cat.budgeted, total, 10000)}", height: "2" }
                        }
                    }
                }
            }
        }
    }
}
