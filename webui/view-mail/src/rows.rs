use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::Tag;
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_model::MailMessage;
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::words::{received_words, state_tone, state_words};

/// The column names over the messages, drawn where the rows are a table.
#[component]
pub(crate) fn MessageHeader() -> Element {
    rsx! {
        div { class: "mth", "aria-hidden": "true",
            span { "Received" }
            span { "From" }
            span { "Subject" }
            span { "Merchant" }
            span { class: "n", "Amount" }
            span { "State" }
        }
    }
}

/// The day a group of messages came, heavier than the rows under it.
#[component]
pub(crate) fn DayRow(label: String, count: usize) -> Element {
    rsx! {
        div { class: "mg",
            h2 { "{label}" }
            span { class: "n", "{count}" }
        }
    }
}

/// What a row shows, the same whether it opens the message or selects it.
#[component]
fn RowCells(message: MailMessage) -> Element {
    let now = use_api().clock().now;
    let when = received_words(&message, now);
    let from = message.from_words();
    let merchant = message.merchant.clone().unwrap_or_default();
    let figure = message.amount.map(amount).unwrap_or_default();
    let said = state_words(&message);
    let tone = state_tone(message.state);
    rsx! {
        span { class: "mc mwhen", "{when}" }
        span { class: "mfrom trunc", "{from}" }
        span { class: "msub trunc", "{message.subject}" }
        span { class: "mc trunc", "{merchant}" }
        span { class: "n mamt", "{figure}" }
        span { class: "mstate",
            Tag { tone, "{said}" }
        }
    }
}

/// One message: a line of columns on a wide screen; on a phone, who and how much over the
/// subject and what became of it. A press opens it, or selects it while rows are selected.
#[component]
pub(crate) fn MessageRow(message: MailMessage, selection: Selection) -> Element {
    if !selection.is_picking() {
        let to = path::mail(&message.id);
        return rsx! {
            Link { class: "mr", to,
                RowCells { message }
            }
        };
    }
    let is_picked = selection.picked().contains(&message.id);
    let id = message.id.clone();
    rsx! {
        button {
            class: "mr picking",
            r#type: "button",
            "aria-pressed": "{is_picked}",
            onclick: move |event| {
                selection.pick(&id, event.modifiers().shift());
            },
            span { class: if is_picked { "ck on" } else { "ck" }, "aria-hidden": "true",
                if is_picked {
                    Glyph { icon: Icon::Check, size: IconSize::Small }
                }
            }
            RowCells { message }
        }
    }
}
