use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::IconButton;
use fgbudget_webui_model::{Date, RecurringItem};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

use crate::menu::ItemMenu;
use crate::rows::FlagTags;
use crate::words::{day_words, expected, money, next_words, status_class};

/// One figure of the head: what it is over its value.
#[component]
fn Figure(
    #[props(into)] label: String,
    #[props(into)] id: String,
    #[props(into)] value: String,
) -> Element {
    rsx! {
        div {
            span { "{label}" }
            span { id: "{id}", "{value}" }
        }
    }
}

/// One item's top: its name, status and flags, the pencil and the menu, and its figures.
#[component]
pub(crate) fn Head(
    item: RecurringItem,
    today: Date,
    onedit: EventHandler<()>,
    ondelete: EventHandler<()>,
) -> Element {
    let can_write = use_api().is_writer();
    let last = match (item.last_charge_date, item.last_charge_amount) {
        (Some(date), Some(paid)) => format!("{}, {}", day_words(date, today), amount(paid)),
        (Some(date), None) => day_words(date, today),
        _ => "None yet".to_owned(),
    };
    let cost = |value: Option<i64>| value.map_or_else(|| "Varies".to_owned(), money);
    let set_aside = if item.set_aside { "Yes" } else { "No" };
    let filed: Vec<String> = [item.category.clone(), item.account.clone()]
        .into_iter()
        .flatten()
        .collect();
    let filed = if filed.is_empty() {
        "Recurring".to_owned()
    } else {
        filed.join(" · ")
    };
    rsx! {
        section { class: "band rhead", "aria-label": "{item.name}",
            div {
                div { class: "lbl", "{filed}" }
                h1 { class: "cattl", id: "rec-name", "{item.name}" }
                div { class: "rtags",
                    span { class: status_class(item.status), id: "rec-status", "{item.status.label()}" }
                    FlagTags { flags: item.flags }
                }
            }
            if can_write {
                div { class: "rha",
                    IconButton { icon: Icon::Edit, label: "Edit {item.name}", onclick: move |_| onedit.call(()) }
                    ItemMenu { item: item.clone(), ondelete }
                }
            }
            div { class: "rfig",
                Figure { label: "Expected", id: "item-expected", value: expected(item.amount_low, item.amount_high) }
                Figure { label: "Cadence", id: "item-cadence", value: item.cadence.label() }
                Figure { label: "Next due", id: "item-next", value: next_words(item.next_due, today) }
                Figure { label: "Last charge", id: "item-last", value: last }
                Figure { label: "Monthly", id: "item-monthly", value: cost(item.monthly) }
                Figure { label: "Yearly", id: "item-annual", value: cost(item.annual) }
                Figure { label: "Set aside", id: "item-set-aside", value: set_aside }
            }
        }
    }
}
