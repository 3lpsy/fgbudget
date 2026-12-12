use dioxus::prelude::*;
use fgbudget_webui_component_kit::Section;
use fgbudget_webui_model::{MailCandidate, MailDetail, MailSource, MailState};
use fgbudget_webui_money::amount;
use fgbudget_webui_sitemap::path;

use crate::choices::Choices;
use crate::words::source_words;

/// One value read from the message: what it is, the value, and which reader found it.
#[component]
fn ReadRow(
    #[props(into)] label: String,
    #[props(into)] id: String,
    value: Option<String>,
    source: Option<MailSource>,
) -> Element {
    let shown = value.unwrap_or_else(|| "Not found".to_owned());
    rsx! {
        div { class: "rw one mread",
            span { class: "c", "{label}" }
            span { class: "p trunc", id: "{id}", "{shown}" }
            span { class: "r", "{source_words(source)}" }
        }
    }
}

/// The transaction a message is tied to, on one line.
fn transaction_line(found: &MailCandidate) -> String {
    let mut parts = vec![found.date.short()];
    parts.extend(found.payee.clone());
    parts.extend(found.account.clone());
    parts.push(amount(found.amount));
    parts.join(" · ")
}

/// What was read of a message and by which reader, what a rule or a person chose for its
/// transaction, and the transaction it is tied to.
#[component]
pub(crate) fn WhatWasRead(detail: MailDetail, choices: Choices) -> Element {
    let message = &detail.message;
    let named = |id: &Option<String>| id.as_deref().map(|id| choices.name_of(id));
    let tied = match message.state {
        MailState::Created => "Made",
        _ => "Matched to",
    };
    rsx! {
        Section { title: "What was read",
            ReadRow { label: "Merchant", id: "mail-merchant", value: message.merchant.clone(), source: message.merchant_by }
            ReadRow { label: "Amount", id: "mail-amount", value: message.amount.map(amount), source: message.amount_by }
            ReadRow { label: "Date", id: "mail-date", value: message.date.map(|date| date.short()), source: message.date_by }
            ReadRow { label: "Order number", id: "mail-order", value: message.order_number.clone(), source: None }
        }
        if message.payee_id.is_some() || message.category_id.is_some() || message.account_id.is_some() {
            Section { title: "Chosen",
                if let Some(name) = named(&message.payee_id) {
                    ReadRow { label: "Payee", id: "mail-payee", value: Some(name), source: None }
                }
                if let Some(name) = named(&message.category_id) {
                    ReadRow { label: "Category", id: "mail-category", value: Some(name), source: None }
                }
                if let Some(name) = named(&message.account_id) {
                    ReadRow { label: "Account", id: "mail-account-chosen", value: Some(name), source: None }
                }
            }
        }
        if let Some(found) = detail.transaction.clone() {
            Section { title: "Transaction",
                div { class: "rw one mread",
                    span { class: "c", "{tied}" }
                    span { class: "p trunc", id: "mail-transaction", "{transaction_line(&found)}" }
                }
            }
        }
        if message.proposal_id.is_some() {
            p { class: "body hint",
                "A proposal from this message waits in the "
                Link { class: "link", to: path::INBOX, "inbox" }
                "."
            }
        }
    }
}
