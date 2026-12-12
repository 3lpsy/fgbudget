use dioxus::prelude::*;
use fgbudget_webui_component_kit::Tag;
use fgbudget_webui_model::{Date, RecurringFlags, RecurringItem, RecurringStatus};
use fgbudget_webui_money::amount;
use fgbudget_webui_sitemap::path;

use crate::words::{expected, flag_tags, next_words};

/// The flags that are up, as small tags.
#[component]
pub(crate) fn FlagTags(flags: RecurringFlags) -> Element {
    rsx! {
        for (word, tone) in flag_tags(flags) {
            Tag { key: "{word}", tone, "{word}" }
        }
    }
}

/// The column names over the items, drawn where the rows are a table.
#[component]
pub(crate) fn ItemHeader() -> Element {
    rsx! {
        div { class: "rth", "aria-hidden": "true",
            span { "Name" }
            span { "Cadence" }
            span { class: "n", "Amount" }
            span { "Next due" }
            span { "Account" }
            span { "Category" }
            span { class: "n", "Monthly" }
            span { "Flags" }
        }
    }
}

/// The row a status heads, heavier than the items under it.
#[component]
pub(crate) fn GroupRow(status: RecurringStatus, count: usize) -> Element {
    rsx! {
        div { class: "rg",
            h2 { "{status.label()}" }
            span { class: "n", "{count}" }
        }
    }
}

/// One item: a line of columns on a wide screen, its name and amount over its details on a
/// phone. A press opens its page.
#[component]
pub(crate) fn ItemRow(item: RecurringItem, today: Date) -> Element {
    let next = next_words(item.next_due, today);
    let account = item.account.clone().unwrap_or_default();
    let category = item.category.clone().unwrap_or_default();
    let monthly = item.monthly.map(amount).unwrap_or_default();
    let mut details = vec![item.cadence.label().to_owned(), next.clone()];
    details.extend(item.account.clone());
    let details = details.join(" · ");
    let class = if item.is_running() { "rr" } else { "rr off" };
    rsx! {
        Link { class, to: path::recurring(&item.id),
            span { class: "nm",
                span { class: "name trunc", "{item.name}" }
            }
            span { class: "rc", "{item.cadence.label()}" }
            span { class: "n ramt", "{expected(item.amount_low, item.amount_high)}" }
            span { class: "rc", "{next}" }
            span { class: "rc trunc", "{account}" }
            span { class: "rc trunc", "{category}" }
            span { class: "rc n", "{monthly}" }
            span { class: "rflags",
                FlagTags { flags: item.flags }
            }
            span { class: "sub",
                FlagTags { flags: item.flags }
                span { "{details}" }
            }
        }
    }
}
