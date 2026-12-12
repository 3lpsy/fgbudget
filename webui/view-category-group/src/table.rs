use dioxus::prelude::*;
use fgbudget_webui_component_kit::Section;
use fgbudget_webui_money::{amount, whole};
use fgbudget_webui_sitemap::path;

use crate::figures::Row;

/// A figure of the table, with cents only when the month has any. Nothing until it loads.
pub(crate) fn cell(value: Option<i64>, has_cents: bool) -> String {
    match value {
        Some(value) if has_cents => amount(value),
        Some(value) => whole(value),
        None => String::new(),
    }
}

/// What a phone shows under an expense category's name, where the columns do not fit.
pub(crate) fn sub(row: &Row, has_cents: bool) -> String {
    match (row.spent, row.budgeted) {
        (Some(spent), Some(budgeted)) => format!(
            "Spent {} of {}",
            cell(Some(spent), has_cents),
            cell(Some(budgeted), has_cents)
        ),
        _ => String::new(),
    }
}

/// The group's categories with the month's figures. A name leads to the category's page.
#[component]
pub(crate) fn Categories(rows: Vec<Row>, is_income: bool, has_cents: bool) -> Element {
    rsx! {
        Section { title: "Categories",
            if rows.is_empty() {
                p { class: "body dim", id: "cgroup-none", "No categories here." }
            } else {
                div { class: "gph", "aria-hidden": "true",
                    span { "Category" }
                    if is_income {
                        span {}
                        span {}
                        span { class: "n", "Received" }
                    } else {
                        span { class: "n", "Budgeted" }
                        span { class: "n", "Spent" }
                        span { class: "n", "Balance" }
                    }
                }
            }
            div { id: "cgroup-categories", role: "list",
                for row in rows {
                    div {
                        key: "{row.id}",
                        class: if row.is_hidden { "gpr off" } else { "gpr" },
                        role: "listitem",
                        Link { class: "nm", to: path::category(&row.id),
                            span { class: "name",
                                "{row.name}"
                                if row.is_hidden {
                                    span { class: "tag", "Hidden" }
                                }
                            }
                            span { class: "sub", "{sub(&row, has_cents)}" }
                        }
                        if is_income {
                            span { class: "cw" }
                            span { class: "cw" }
                            span { class: "n bal", "{cell(row.spent, has_cents)}" }
                        } else {
                            span { class: "n cw", "{cell(row.budgeted, has_cents)}" }
                            span { class: "n cw dim", "{cell(row.spent, has_cents)}" }
                            span { class: if row.is_over() { "n bal neg" } else { "n bal" }, "{cell(row.balance, has_cents)}" }
                        }
                    }
                }
            }
        }
    }
}
