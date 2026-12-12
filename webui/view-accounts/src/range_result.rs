use dioxus::prelude::*;
use fgbudget_webui_model::{Account, BankRangeExport, BankRangeSync};

use crate::range_words::{csv_href, duplicates_words, imported_words, name_of, returned_words};

/// What a range sync did, account by account: what the bank returned, then what importing
/// it did.
#[component]
pub(crate) fn SyncResult(result: BankRangeSync, accounts: Vec<Account>) -> Element {
    rsx! {
        div { id: "range-result", role: "status",
            for account in result.accounts.clone() {
                div { key: "{account.returned.account_id}", class: "field",
                    span { class: "lab", "{name_of(&accounts, &account.returned.account_id)}" }
                    p { class: "hint", "{returned_words(&account.returned)}" }
                    p { class: "hint", "{imported_words(&account)}" }
                }
            }
            if let Some(words) = duplicates_words(result.duplicates) {
                p { class: "hint", "{words}" }
            }
            for notice in result.notices.clone() {
                p { class: "hint", "{notice}" }
            }
        }
    }
}

/// What the bank returned for an export, account by account, and the file to download.
#[component]
pub(crate) fn ExportResult(result: BankRangeExport, accounts: Vec<Account>) -> Element {
    rsx! {
        div { id: "range-result", role: "status",
            for returned in result.accounts.clone() {
                div { key: "{returned.account_id}", class: "field",
                    span { class: "lab", "{name_of(&accounts, &returned.account_id)}" }
                    p { class: "hint", "{returned_words(&returned)}" }
                }
            }
            for notice in result.notices.clone() {
                p { class: "hint", "{notice}" }
            }
            div { class: "foot",
                a {
                    class: "btn q",
                    id: "range-download",
                    href: "{csv_href(&result.csv)}",
                    "download": "{result.file_name}",
                    "Download CSV"
                }
            }
        }
    }
}
