use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Tag, Tone};
use fgbudget_webui_model::BudgetMonth;
use fgbudget_webui_sitemap::path;

use crate::logic::cell;

/// Where the rows without a category of the month shown are listed.
fn unfiled(month: &BudgetMonth) -> String {
    let shown = month.month.to_string();
    path::transactions_unfiled(&shown, &shown)
}

/// The Uncategorized pseudo category: the last row of the table, in no group, shown while
/// the month has spending to file. It has nothing to budget, move or cover; its name leads
/// to the rows that need a category.
#[component]
pub(crate) fn UncategorizedRow(month: BudgetMonth) -> Element {
    let has_cents = month.is_with_cents();
    let row = &month.uncategorized;
    rsx! {
        div { class: "tr pseudo", id: "uncategorized-row", role: "row",
            span { class: "nm", role: "rowheader",
                Link { class: "name trunc", to: unfiled(&month), title: "Transactions without a category", "{row.name}" }
                Tag { tone: Tone::Warn,
                    "{row.count}"
                    span { class: "wide-only", " to file" }
                }
            }
            span { class: "n none", role: "cell", "none" }
            span { class: "n spent", role: "cell", "{cell(-row.spent, has_cents)}" }
            span { class: "n none", role: "cell", "none" }
            span { class: "n hist", role: "cell", "{cell(-row.previous_spent, has_cents)}" }
            span { class: "n hist", role: "cell", "{cell(-row.average_spent, has_cents)}" }
        }
    }
}

/// Beside income: money that came in and has no category yet. It is in no total, since only
/// a category says whether it is income or a refund.
#[component]
pub(crate) fn ReceivedUnfiled(month: BudgetMonth) -> Element {
    let received = month.uncategorized.received;
    let has_cents = month.is_with_cents() || fgbudget_webui_money::is_fractional(received);
    rsx! {
        if received > 0 {
            Link { class: "tag warn", id: "received-unfiled", to: unfiled(&month),
                "{cell(received, has_cents)}"
                span { class: "wide-only", " received," }
                " not filed"
            }
        }
    }
}
