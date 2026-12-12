use dioxus::prelude::*;
use fgbudget_webui_component_kit::Sheet;
use fgbudget_webui_component_transactions::TransactionRow;
use fgbudget_webui_model::{Split, Transaction};
use fgbudget_webui_money::signed;
use fgbudget_webui_sitemap::path;

pub(crate) fn category_amount(parts: &[Split], amount: i64, category: &str) -> i64 {
    if parts.is_empty() {
        return amount;
    }
    parts
        .iter()
        .filter(|part| part.category_id.as_deref() == Some(category))
        .map(|part| part.amount)
        .sum()
}

fn payee(transaction: &Transaction) -> &str {
    if transaction.payee_name.is_empty() {
        "No payee"
    } else {
        &transaction.payee_name
    }
}

#[component]
pub(crate) fn Ledger(transactions: Vec<Transaction>, category_id: String) -> Element {
    let mut viewed = use_signal(|| None::<Transaction>);
    rsx! {
        div { class: "txs cat-ledger",
            div { class: "cat-ledger-head", "aria-hidden": "true",
                span { "Date" } span { "Payee" } span { class: "cat-acct", "Account" } span { class: "n", "Amount" }
            }
            for tx in transactions {
                TransactionRow {
                    key: "{tx.id}",
                    transaction: tx.clone(),
                    onread: move |tx| viewed.set(Some(tx)),
                    content: rsx! {
                        time { class: "cat-date", datetime: "{tx.date}", title: "{tx.date.with_year()}", "{tx.date.short()}" }
                        span { class: "cat-payee",
                            strong { "{payee(&tx)}" }
                            small { class: "cat-phone-acct", "{tx.account_name}" }
                            if tx.pending { small { "Pending" } }
                            if tx.is_split() { small { "Category share · split" } }
                        }
                        span { class: "cat-acct", "{tx.account_name}" }
                        span { class: "n", "{signed(category_amount(&tx.splits, tx.amount, &category_id))}" }
                    },
                }
            }
        }
        if let Some(tx) = viewed() {
            Sheet { title: "Transaction details", close_label: "Done", onclose: move |()| viewed.set(None),
                dl { class: "cat-tx-details",
                    dt { "Payee" } dd { "{payee(&tx)}" }
                    dt { "Date" } dd { "{tx.date.with_year()}" }
                    dt { "Account" } dd { Link { class: "link", to: path::account(&tx.account_id), "{tx.account_name}" } }
                    dt { "Amount" } dd { "{signed(tx.amount)}" }
                    if let Some(category) = &tx.category_name {
                        dt { "Category" } dd { "{category}" }
                    }
                    if let (Some(id), Some(name)) = (&tx.transfer_account_id, &tx.transfer_account_name) {
                        dt { "Transfer account" } dd { Link { class: "link", to: path::account(id), "{name}" } }
                    }
                    dt { "Status" } dd {
                        if tx.pending { "Pending" } else if tx.reconciled { "Reconciled" } else if tx.cleared { "Cleared" } else { "Uncleared" }
                    }
                    if !tx.notes.is_empty() { dt { "Notes" } dd { "{tx.notes}" } }
                }
                if tx.is_split() {
                    h3 { "Split amounts" }
                    for part in &tx.splits {
                        div { class: "cat-split",
                            span { "{part.category_name.as_deref().unwrap_or(\"No category\")}" }
                            span { class: "n", "{signed(part.amount)}" }
                            if !part.notes.is_empty() { small { "{part.notes}" } }
                        }
                    }
                }
            }
        }
    }
}
