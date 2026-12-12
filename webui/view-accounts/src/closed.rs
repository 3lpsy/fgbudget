use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_component_icons::Glyph;
use fgbudget_webui_component_kit::{Options, Section};
use fgbudget_webui_model::Account;
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::refusal::toast_refusal;
use crate::status::icon;
use crate::write::put;

/// The open accounts that may take a closing account's balance: every one but itself.
pub(crate) fn others(open: &[Account], closing_id: &str) -> Options {
    open.iter()
        .filter(|account| account.id != closing_id)
        .map(|account| (account.id.clone(), account.name.clone()))
        .collect()
}

/// The closed accounts, under the open ones: each still leads to its transactions and can
/// be reopened.
#[component]
pub(crate) fn ClosedAccounts(accounts: Vec<Account>) -> Element {
    let api = use_api();
    // The account being reopened, so its button is busy until the server has answered.
    let mut reopening = use_signal(|| None::<String>);
    rsx! {
        Section { title: "Closed",
            for account in accounts {
                div { key: "{account.id}", class: "ac off",
                    Glyph { icon: icon(account.kind) }
                    Link { class: "nm trunc", to: path::account(&account.id), "{account.name}" }
                    span { class: "n bal", "{amount(account.balance)}" }
                    span { class: "st", "Closed" }
                    span { class: "do",
                        if api.is_writer() {
                            button {
                                class: "act",
                                r#type: "button",
                                "aria-label": "Reopen {account.name}",
                                disabled: reopening().is_some(),
                                onclick: {
                                    let (id, name) = (account.id.clone(), account.name.clone());
                                    move |_| {
                                        let (backend, id, name) = (api.backend(), id.clone(), name.clone());
                                        reopening.set(Some(id.clone()));
                                        spawn_forever(async move {
                                            let answer = backend.reopen_account(&id).await;
                                            put(reopening, None);
                                            match answer {
                                                Ok(()) => {
                                                    api.changed();
                                                    api.toast(format!("Reopened {name}"));
                                                }
                                                Err(error) => toast_refusal(api, &error),
                                            }
                                        });
                                    }
                                },
                                if reopening() == Some(account.id.clone()) { "Reopening…" } else { "Reopen" }
                            }
                        }
                    }
                }
            }
        }
    }
}
