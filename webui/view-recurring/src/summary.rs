use dioxus::prelude::*;
use fgbudget_webui_model::RecurringSummary;

use crate::words::money;

/// What falls due in a window: how many and how much, or none.
fn due_words(count: u32, minor: i64) -> String {
    match count {
        0 => "None".to_owned(),
        _ => format!("{count} · {}", money(minor)),
    }
}

/// The page's top: what the active items cost a month and a year, what falls due soon and how
/// many need a look.
#[component]
pub(crate) fn SummaryBand(summary: RecurringSummary, onbreakdown: EventHandler<()>) -> Element {
    let due_7 = due_words(summary.due_7_count, summary.due_7_amount);
    let due_30 = due_words(summary.due_30_count, summary.due_30_amount);
    rsx! {
        section { class: "band rsum", "aria-label": "Recurring summary",
            div {
                div { class: "lbl", "Monthly net" }
                div { class: "fig", id: "rec-monthly", "{money(summary.monthly)}" }
            }
            button { class: "link", r#type: "button", onclick: move |_| onbreakdown.call(()), "Breakdown" }
            div { class: "rfig",
                div {
                    span { "Yearly net" }
                    span { id: "rec-annual", "{money(summary.annual)}" }
                }
                div {
                    span { "Due in 7 days" }
                    span { id: "rec-due-7", "{due_7}" }
                }
                div {
                    span { "Due in 30 days" }
                    span { id: "rec-due-30", "{due_30}" }
                }
                div { class: if summary.flagged > 0 { "warn" },
                    span { "Need a look" }
                    span { id: "rec-flagged", "{summary.flagged}" }
                }
            }
        }
    }
}
